use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base TrafficStats.java#setThreadStatsTag, clearThreadStatsTag
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/net/TrafficStats;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "setThreadStatsTag",
            proto: "(I)V",
            handler: account_socket_traffic,
        },
        MethodSpec {
            name: "clearThreadStatsTag",
            proto: "()V",
            handler: account_socket_traffic,
        },
    ],
}];

fn account_socket_traffic(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
