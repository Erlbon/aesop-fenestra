use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::javax::net::ssl::values::{array_list, is_null_reference};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_ENUM, ACC_FINAL, ACC_PUBLIC,
};

const PROXY: &str = "Ljava/net/Proxy;";
const PROXY_TYPE: &str = "Ljava/net/Proxy$Type;";
const NO_PROXY: &str = "Ljava/net/Proxy;:NO_PROXY";
const PROXY_SELECTOR: &str = "Ljava/net/ProxySelector;";
const PROXY_TYPES: &[&str] = &["DIRECT", "HTTP", "SOCKS"];

// cite: libcore Proxy.java#Proxy, NO_PROXY, type, address
// cite: libcore ProxySelector.java#ProxySelector, getDefault
// cite: libcore ProxySelector.java#select
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: PROXY_TYPE,
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_ENUM,
        new_instance: None,
        enum_constants: PROXY_TYPES,
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Proxy.java#Type
            MethodSpec {
                name: "values",
                proto: "()[Ljava/net/Proxy$Type;",
                handler: proxy_type_values,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: PROXY,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "NO_PROXY",
            type_descriptor: PROXY,
            value: StaticFieldValue::Dynamic(no_proxy),
        }],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "type",
                proto: "()Ljava/net/Proxy$Type;",
                handler: proxy_type,
            },
            MethodSpec {
                name: "address",
                proto: "()Ljava/net/SocketAddress;",
                handler: proxy_address,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: PROXY_SELECTOR,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: selector_init,
            },
            MethodSpec {
                name: "getDefault",
                proto: "()Ljava/net/ProxySelector;",
                handler: selector_get_default,
            },
            MethodSpec {
                name: "select",
                proto: "(Ljava/net/URI;)Ljava/util/List;",
                handler: selector_select,
            },
        ],
    },
];

fn no_proxy(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(NO_PROXY)))
}

fn is_no_proxy(value: &DexValue) -> bool {
    matches!(value, DexValue::Reference(reference) if &**reference == NO_PROXY)
}

fn proxy_type_values(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let elements = PROXY_TYPES
        .iter()
        .map(|name| DexValue::Reference(Rc::from(format!("{PROXY_TYPE}.{name}"))))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[Ljava/net/Proxy$Type;", elements),
    )))
}

fn proxy_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if !is_no_proxy(receiver) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("{PROXY_TYPE}.DIRECT")),
    ))))
}

fn proxy_address(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    if !is_no_proxy(receiver) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn selector_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn selector_get_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object(PROXY_SELECTOR),
    )))
}

fn selector_select(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(uri) = call.arg(1) else {
        return Ok(None);
    };
    if is_null_reference(uri) {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "uri == null",
        )));
    }
    let proxies = array_list(call, vec![DexValue::Reference(Rc::from(NO_PROXY))])?;
    Ok(Some(DexExecutionResult::Value(proxies)))
}
