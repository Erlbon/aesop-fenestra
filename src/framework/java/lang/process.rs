use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::java::net::errors;
use crate::framework::java_calls::export;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, MethodSpec, ACC_FINAL,
};

const BUILDER: &str = "Ljava/lang/ProcessBuilder;";
const FILE: &str = "Ljava/io/File;";
const PROCESS: &str = "Ljava/lang/Process;";
const STRINGS: &str = "[Ljava/lang/String;";

// cite: libcore System.java#initUnchangeableSystemProperties, getenv
const ENVIRONMENT: &[(&str, &str)] = &[
    ("ANDROID_ART_ROOT", "/apex/com.android.art"),
    ("ANDROID_DATA", "/data"),
    ("ANDROID_ROOT", "/system"),
    ("EXTERNAL_STORAGE", "/sdcard"),
    ("PATH", "/system/bin"),
];

pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/lang/ProcessImpl;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    // cite: libcore ProcessImpl.java#start
    methods: methods![
        "start" "([Ljava/lang/String;Ljava/util/Map;Ljava/lang/String;[Ljava/lang/ProcessBuilder$Redirect;Z)Ljava/lang/Process;" => |call| {
            let message = "error=2, No such file or directory";
            Ok(Some(errors::throw(call, "Ljava/io/IOException;", message)))
        },
    ],
}];

pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    // cite: libcore ProcessEnvironment.java#environ
    (
        "Ljava/lang/ProcessEnvironment;",
        methods!["environ" "()[[B" => environ],
    ),
];

fn environ(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let vm = call.vm();
    let bytes = |text: &str| {
        let bytes = text.bytes().map(|byte| DexValue::Int(byte.into()));
        vm.allocate_filled_array("[B".to_owned(), bytes.collect())
    };
    let texts = ENVIRONMENT.iter().flat_map(|(name, value)| [*name, *value]);
    let array = vm.allocate_filled_array("[[B".to_owned(), texts.map(bytes).collect());
    Ok(Some(DexExecutionResult::Value(array)))
}

pub(crate) fn get_variable(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(name) = call.arg(0).and_then(|name| call.vm().string_text(name)) else {
        return Ok(None);
    };
    let found = ENVIRONMENT.iter().find(|(known, _)| *known == name);
    Ok(Some(DexExecutionResult::Value(match found {
        Some((_, value)) => DexValue::String((*value).into()),
        None => DexValue::Null,
    })))
}

pub(crate) fn get_environment(call: &mut FrameworkCall<'_>) -> HandlerResult {
    const MAP: &str = "Ljava/util/Map;";
    let environment = "Ljava/lang/ProcessEnvironment;";
    let map = call
        .vm()
        .call_java_static(environment, "getenv", &[], MAP, &[], call.depth())?;
    Ok(Some(DexExecutionResult::Value(map)))
}

// cite: libcore Runtime.java#exec
pub(crate) fn exec(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([_, command, options @ ..]) = call.args() else {
        return Ok(None);
    };
    let (vm, depth) = (call.vm(), call.depth());
    let command = match vm.string_text(command) {
        Some(line) => {
            let words: Vec<_> = line
                .split_ascii_whitespace()
                .map(|word| DexValue::String(word.into()))
                .collect();
            if words.is_empty() {
                let class = "Ljava/lang/IllegalArgumentException;";
                return Ok(Some(errors::throw(call, class, "Empty command")));
            }
            vm.allocate_filled_array(STRINGS.to_owned(), words)
        }
        None => command.clone(),
    };
    let option = |index: usize| [options.get(index).cloned().unwrap_or(DexValue::Null)];
    let builder = vm.new_java_object(BUILDER, &[STRINGS], &[command], depth)?;
    export!(vm.try_java_method(
        &builder,
        "environment",
        &[STRINGS],
        BUILDER,
        &option(0),
        depth
    ));
    export!(vm.try_java_method(&builder, "directory", &[FILE], BUILDER, &option(1), depth));
    let process = export!(vm.try_java_method(&builder, "start", &[], PROCESS, &[], depth));
    Ok(Some(DexExecutionResult::Value(process)))
}
