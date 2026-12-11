use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_ABSTRACT, ACC_FINAL,
    ACC_PUBLIC,
};

use super::job_runner;

pub(crate) const JOB_SERVICE: &str = "Landroid/app/job/JobService;";
pub(crate) const JOB_PARAMETERS: &str = "Landroid/app/job/JobParameters;";

pub(crate) const STOP_REASON_CANCELLED_BY_APP: i32 = 1;
pub(crate) const STOP_REASON_CONSTRAINT_CONNECTIVITY: i32 = 7;

pub(crate) const PARAMETER_JOB_ID: &str = "jobId";
pub(crate) const PARAMETER_NAMESPACE: &str = "jobNamespace";
pub(crate) const PARAMETER_EXTRAS: &str = "extras";
pub(crate) const PARAMETER_NETWORK: &str = "network";
pub(crate) const PARAMETER_DEADLINE_EXPIRED: &str = "overrideDeadlineExpired";
pub(crate) const PARAMETER_STOP_REASON: &str = "stopReason";

pub(crate) fn parameter_field(name: &str) -> DexFieldId {
    let type_descriptor = match name {
        PARAMETER_EXTRAS => "Landroid/os/PersistableBundle;",
        PARAMETER_NAMESPACE => "Ljava/lang/String;",
        PARAMETER_NETWORK => "Landroid/net/Network;",
        PARAMETER_DEADLINE_EXPIRED => "Z",
        _ => "I",
    };
    DexFieldId {
        class_descriptor: JOB_PARAMETERS.to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

// cite: frameworks-base JobService.java#JobService, onStartJob, onStopJob, jobFinished
// cite: frameworks-base JobParameters.java#JobParameters, getJobId, getExtras, getNetwork, isOverrideDeadlineExpired, getStopReason, STOP_REASON_UNDEFINED, STOP_REASON_CANCELLED_BY_APP, STOP_REASON_PREEMPT, STOP_REASON_TIMEOUT, STOP_REASON_DEVICE_STATE, STOP_REASON_CONSTRAINT_BATTERY_NOT_LOW, STOP_REASON_CONSTRAINT_CHARGING, STOP_REASON_CONSTRAINT_CONNECTIVITY, STOP_REASON_CONSTRAINT_IDLE, STOP_REASON_CONSTRAINT_STORAGE_NOT_LOW
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: JOB_SERVICE,
        superclass: Some("Landroid/app/Service;"),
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
                handler: init,
            },
            MethodSpec {
                name: "jobFinished",
                proto: "(Landroid/app/job/JobParameters;Z)V",
                handler: job_finished,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: JOB_PARAMETERS,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec::int("STOP_REASON_UNDEFINED", 0),
            StaticFieldSpec::int("STOP_REASON_CANCELLED_BY_APP", STOP_REASON_CANCELLED_BY_APP),
            StaticFieldSpec::int("STOP_REASON_PREEMPT", 2),
            StaticFieldSpec::int("STOP_REASON_TIMEOUT", 3),
            StaticFieldSpec::int("STOP_REASON_DEVICE_STATE", 4),
            StaticFieldSpec::int("STOP_REASON_CONSTRAINT_BATTERY_NOT_LOW", 5),
            StaticFieldSpec::int("STOP_REASON_CONSTRAINT_CHARGING", 6),
            StaticFieldSpec::int(
                "STOP_REASON_CONSTRAINT_CONNECTIVITY",
                STOP_REASON_CONSTRAINT_CONNECTIVITY,
            ),
            StaticFieldSpec::int("STOP_REASON_CONSTRAINT_IDLE", 8),
            StaticFieldSpec::int("STOP_REASON_CONSTRAINT_STORAGE_NOT_LOW", 9),
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getJobId",
                proto: "()I",
                handler: get_job_id,
            },
            MethodSpec {
                name: "getTriggeredContentUris",
                proto: "()[Landroid/net/Uri;",
                handler: get_triggered_content,
            },
            MethodSpec {
                name: "getTriggeredContentAuthorities",
                proto: "()[Ljava/lang/String;",
                handler: get_triggered_content,
            },
            MethodSpec {
                name: "getJobNamespace",
                proto: "()Ljava/lang/String;",
                handler: get_job_namespace,
            },
            MethodSpec {
                name: "getExtras",
                proto: "()Landroid/os/PersistableBundle;",
                handler: get_extras,
            },
            MethodSpec {
                name: "getNetwork",
                proto: "()Landroid/net/Network;",
                handler: get_network,
            },
            MethodSpec {
                name: "isOverrideDeadlineExpired",
                proto: "()Z",
                handler: is_override_deadline_expired,
            },
            MethodSpec {
                name: "getStopReason",
                proto: "()I",
                handler: get_stop_reason,
            },
        ],
    },
];

fn init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base JobService.java#jobFinished
// cite: frameworks-base JobServiceContext.java#doJobFinished, handleFinishedLocked
fn job_finished(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(parameters), Some(DexValue::Int(wants_reschedule))) = (call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    job_runner::finish_job(call.vm(), parameters, *wants_reschedule != 0)?;
    Ok(Some(DexExecutionResult::Void))
}

fn read_parameter(call: &FrameworkCall<'_>, name: &str) -> Option<DexValue> {
    let receiver = call.arg(0)?;
    call.vm()
        .read_stored_instance_field(receiver, &parameter_field(name))
}

fn get_job_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(match read_parameter(call, PARAMETER_JOB_ID) {
        Some(DexValue::Int(value)) => Some(DexExecutionResult::Int(value)),
        _ => None,
    })
}

// cite: frameworks-base JobParameters.java#getTriggeredContentUris, getTriggeredContentAuthorities
fn get_triggered_content(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn get_job_namespace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_parameter(call, PARAMETER_NAMESPACE).map(DexExecutionResult::Value))
}

fn get_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_parameter(call, PARAMETER_EXTRAS).map(DexExecutionResult::Value))
}

fn get_network(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(read_parameter(call, PARAMETER_NETWORK).map(DexExecutionResult::Value))
}

fn is_override_deadline_expired(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(match read_parameter(call, PARAMETER_DEADLINE_EXPIRED) {
        Some(DexValue::Int(value)) => Some(DexExecutionResult::Int(value)),
        _ => None,
    })
}

fn get_stop_reason(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(match read_parameter(call, PARAMETER_STOP_REASON) {
        Some(DexValue::Int(value)) => Some(DexExecutionResult::Int(value)),
        _ => None,
    })
}
