use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::java::lang::reflect_impl::class_reference_descriptor_from_value;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: libcore ServiceLoader.java#ServiceLoader, load, iterator, parse, parseLine
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/util/ServiceLoader;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/lang/Iterable;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: libcore ServiceLoader.java#load
        MethodSpec {
            name: "load",
            proto: "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
            handler: load,
        },
        MethodSpec {
            name: "load",
            proto: "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
            handler: load,
        },
        // cite: libcore ServiceLoader.java#iterator, reload
        MethodSpec {
            name: "iterator",
            proto: "()Ljava/util/Iterator;",
            handler: iterator,
        },
        MethodSpec {
            name: "reload",
            proto: "()V",
            handler: reload,
        },
    ],
}];

fn descriptor_to_binary_name(descriptor: &str) -> Option<String> {
    let inner = descriptor.strip_prefix('L')?.strip_suffix(';')?;
    Some(inner.replace('/', "."))
}

fn binary_name_to_descriptor(name: &str) -> String {
    format!("L{};", name.replace('.', "/"))
}

// cite: libcore ServiceLoader.java#parseLine
fn parse_service_provider_names(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut names = Vec::new();
    for raw_line in text.lines() {
        let stripped = raw_line.split('#').next().unwrap_or("");
        let name = stripped.trim();
        if name.is_empty() || name.contains(' ') || name.contains('\t') {
            continue;
        }
        if !names.iter().any(|existing| existing == name) {
            names.push(name.to_owned());
        }
    }
    names
}

fn load(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.is_empty() || args.len() > 2 {
        return Ok(None);
    }
    let service_class = args[0].clone();
    let mut providers = Vec::new();
    if let Some(service_desc) = class_reference_descriptor_from_value(&service_class) {
        if let Some(service_name) = descriptor_to_binary_name(service_desc) {
            let entry_name = format!("META-INF/services/{service_name}");
            let bytes = call
                .vm()
                .cached_apk()
                .and_then(|apk| apk.read_optional_file(&entry_name).ok().flatten());
            if let Some(bytes) = bytes {
                for provider_name in parse_service_provider_names(&bytes) {
                    let provider_desc = binary_name_to_descriptor(&provider_name);
                    let init_method = DexMethodId {
                        class_descriptor: provider_desc.clone(),
                        name: "<init>".to_owned(),
                        proto: DexProto {
                            shorty: "V".to_owned(),
                            return_type: "V".to_owned(),
                            parameters: Vec::new(),
                        },
                    };
                    if let Some(resolved) = call
                        .vm()
                        .resolve_exact_method_in_class_hierarchy(&provider_desc, &init_method)?
                    {
                        let instance = call.vm().allocate_object(provider_desc);
                        let outcome = call.vm().execute_method(
                            None,
                            &resolved,
                            Some(&[instance.clone()]),
                            call.depth() + 1,
                        )?;
                        if matches!(outcome, DexExecutionResult::Void) {
                            providers.push(instance);
                        }
                    }
                }
            }
        }
    }

    let loader = call
        .vm()
        .allocate_object("Ljava/util/ServiceLoader;".to_owned());
    let list = call.vm().new_array_list(providers, call.depth())?;
    call.write_field(&loader, &providers_field(), list);
    Ok(Some(DexExecutionResult::Value(loader)))
}

fn providers_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/ServiceLoader;".to_owned(),
        name: "providers".to_owned(),
        type_descriptor: "Ljava/util/List;".to_owned(),
    }
}

fn iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(list) = call
        .arg(0)
        .and_then(|receiver| call.read_field(receiver, &providers_field()))
    else {
        return Ok(None);
    };
    let iterator = call.vm().call_java_method(
        &list,
        "iterator",
        &[],
        "Ljava/util/Iterator;",
        &[],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(iterator)))
}

fn reload(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
