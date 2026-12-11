use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

use super::values::{boolean, field, read_string_array, text_of, STRING, STRING_ARRAY};

pub(crate) const SSL_PARAMETERS: &str = "Ljavax/net/ssl/SSLParameters;";

// cite: libcore SSLParameters.java#SSLParameters, getCipherSuites, setCipherSuites, getProtocols, setProtocols, getEndpointIdentificationAlgorithm, setEndpointIdentificationAlgorithm, getApplicationProtocols, setApplicationProtocols, getNeedClientAuth, setNeedClientAuth, getWantClientAuth, setWantClientAuth
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: SSL_PARAMETERS,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: init,
        },
        MethodSpec {
            name: "<init>",
            proto: "([Ljava/lang/String;)V",
            handler: init_cipher_suites,
        },
        MethodSpec {
            name: "<init>",
            proto: "([Ljava/lang/String;[Ljava/lang/String;)V",
            handler: init_cipher_suites_protocols,
        },
        MethodSpec {
            name: "getCipherSuites",
            proto: "()[Ljava/lang/String;",
            handler: get_cipher_suites,
        },
        MethodSpec {
            name: "setCipherSuites",
            proto: "([Ljava/lang/String;)V",
            handler: set_cipher_suites,
        },
        MethodSpec {
            name: "getProtocols",
            proto: "()[Ljava/lang/String;",
            handler: get_protocols,
        },
        MethodSpec {
            name: "setProtocols",
            proto: "([Ljava/lang/String;)V",
            handler: set_protocols,
        },
        MethodSpec {
            name: "getEndpointIdentificationAlgorithm",
            proto: "()Ljava/lang/String;",
            handler: get_endpoint_identification_algorithm,
        },
        MethodSpec {
            name: "setEndpointIdentificationAlgorithm",
            proto: "(Ljava/lang/String;)V",
            handler: set_endpoint_identification_algorithm,
        },
        MethodSpec {
            name: "getApplicationProtocols",
            proto: "()[Ljava/lang/String;",
            handler: get_application_protocols,
        },
        MethodSpec {
            name: "setApplicationProtocols",
            proto: "([Ljava/lang/String;)V",
            handler: set_application_protocols,
        },
        MethodSpec {
            name: "getNeedClientAuth",
            proto: "()Z",
            handler: get_need_client_auth,
        },
        MethodSpec {
            name: "setNeedClientAuth",
            proto: "(Z)V",
            handler: set_need_client_auth,
        },
        MethodSpec {
            name: "getWantClientAuth",
            proto: "()Z",
            handler: get_want_client_auth,
        },
        MethodSpec {
            name: "setWantClientAuth",
            proto: "(Z)V",
            handler: set_want_client_auth,
        },
    ],
}];

fn cipher_suites_field() -> DexFieldId {
    field(SSL_PARAMETERS, "cipherSuites", STRING_ARRAY)
}

fn protocols_field() -> DexFieldId {
    field(SSL_PARAMETERS, "protocols", STRING_ARRAY)
}

fn endpoint_field() -> DexFieldId {
    field(SSL_PARAMETERS, "identificationAlgorithm", STRING)
}

fn application_protocols_field() -> DexFieldId {
    field(SSL_PARAMETERS, "applicationProtocols", STRING_ARRAY)
}

fn need_client_auth_field() -> DexFieldId {
    field(SSL_PARAMETERS, "needClientAuth", "Z")
}

fn want_client_auth_field() -> DexFieldId {
    field(SSL_PARAMETERS, "wantClientAuth", "Z")
}

pub(crate) struct ParameterValues {
    pub(crate) cipher_suites: Option<Vec<String>>,
    pub(crate) protocols: Option<Vec<String>>,
    pub(crate) endpoint_identification: Option<String>,
    pub(crate) application_protocols: Vec<String>,
}

pub(crate) fn read_parameters(call: &FrameworkCall<'_>, parameters: &DexValue) -> ParameterValues {
    let strings = |name: DexFieldId| {
        call.read_field(parameters, &name)
            .and_then(|array| read_string_array(call, &array))
    };
    ParameterValues {
        cipher_suites: strings(cipher_suites_field()),
        protocols: strings(protocols_field()),
        endpoint_identification: call
            .read_field(parameters, &endpoint_field())
            .and_then(|value| text_of(call, &value)),
        application_protocols: strings(application_protocols_field()).unwrap_or_default(),
    }
}

pub(crate) fn write_parameters(
    call: &FrameworkCall<'_>,
    parameters: &DexValue,
    values: &ParameterValues,
) {
    let array = |items: &Option<Vec<String>>| match items {
        Some(items) => super::values::string_array(call, items),
        None => DexValue::Null,
    };
    call.write_field(
        parameters,
        &cipher_suites_field(),
        array(&values.cipher_suites),
    );
    call.write_field(parameters, &protocols_field(), array(&values.protocols));
    call.write_field(
        parameters,
        &endpoint_field(),
        match &values.endpoint_identification {
            Some(text) => super::values::string_value(text),
            None => DexValue::Null,
        },
    );
    call.write_field(
        parameters,
        &application_protocols_field(),
        super::values::string_array(call, &values.application_protocols),
    );
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let values = ParameterValues {
        cipher_suites: None,
        protocols: None,
        endpoint_identification: None,
        application_protocols: Vec::new(),
    };
    write_parameters(call, receiver, &values);
    Ok(Some(DexExecutionResult::Void))
}

fn init_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(suites)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let values = ParameterValues {
        cipher_suites: read_string_array(call, suites),
        protocols: None,
        endpoint_identification: None,
        application_protocols: Vec::new(),
    };
    write_parameters(call, receiver, &values);
    Ok(Some(DexExecutionResult::Void))
}

fn init_cipher_suites_protocols(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(suites), Some(protocols)) = (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let values = ParameterValues {
        cipher_suites: read_string_array(call, suites),
        protocols: read_string_array(call, protocols),
        endpoint_identification: None,
        application_protocols: Vec::new(),
    };
    write_parameters(call, receiver, &values);
    Ok(Some(DexExecutionResult::Void))
}

fn getter(call: &mut FrameworkCall<'_>, name: DexFieldId) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.read_field(receiver, &name).unwrap_or(DexValue::Null),
    )))
}

fn setter(call: &mut FrameworkCall<'_>, name: DexFieldId) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(value)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    call.write_field(receiver, &name, value.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn flag_getter(
    call: &mut FrameworkCall<'_>,
    name: DexFieldId,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let set = matches!(call.read_field(receiver, &name), Some(DexValue::Int(value)) if value != 0);
    Ok(boolean(set))
}

fn get_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    getter(call, cipher_suites_field())
}

fn set_cipher_suites(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    setter(call, cipher_suites_field())
}

fn get_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    getter(call, protocols_field())
}

fn set_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    setter(call, protocols_field())
}

fn get_endpoint_identification_algorithm(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    getter(call, endpoint_field())
}

fn set_endpoint_identification_algorithm(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    setter(call, endpoint_field())
}

fn get_application_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    getter(call, application_protocols_field())
}

fn set_application_protocols(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    setter(call, application_protocols_field())
}

fn get_need_client_auth(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    flag_getter(call, need_client_auth_field())
}

fn set_need_client_auth(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    setter(call, need_client_auth_field())
}

fn get_want_client_auth(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    flag_getter(call, want_client_auth_field())
}

fn set_want_client_auth(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    setter(call, want_client_auth_field())
}
