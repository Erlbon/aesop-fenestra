use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_FINAL, ACC_PUBLIC,
    ACC_STATIC,
};

pub(crate) const JOB_INFO: &str = "Landroid/app/job/JobInfo;";
const JOB_INFO_BUILDER: &str = "Landroid/app/job/JobInfo$Builder;";
const PERSISTABLE_BUNDLE: &str = "Landroid/os/PersistableBundle;";
const COMPONENT_NAME: &str = "Landroid/content/ComponentName;";
const NETWORK_REQUEST: &str = "Landroid/net/NetworkRequest;";

pub(crate) const NETWORK_TYPE_NONE: i32 = 0;
pub(crate) const NETWORK_TYPE_ANY: i32 = 1;
pub(crate) const NETWORK_TYPE_UNMETERED: i32 = 2;
pub(crate) const NETWORK_TYPE_NOT_ROAMING: i32 = 3;
pub(crate) const NETWORK_TYPE_CELLULAR: i32 = 4;
const BACKOFF_POLICY_LINEAR: i32 = 0;
const BACKOFF_POLICY_EXPONENTIAL: i32 = 1;
const DEFAULT_INITIAL_BACKOFF_MILLIS: i64 = 30_000;
const MIN_PERIODIC_INTERVAL_MILLIS: i64 = 15 * 60 * 1000;
const MIN_PERIODIC_FLEX_MILLIS: i64 = 5 * 60 * 1000;
const PERIODIC_FLEX_FRACTION_PERCENT: i64 = 5;

pub(crate) const JOB_ID: &str = "jobId";
pub(crate) const SERVICE: &str = "service";
pub(crate) const EXTRAS: &str = "extras";
pub(crate) const NETWORK_TYPE: &str = "networkType";
pub(crate) const NETWORK_REQUEST_FIELD: &str = "networkRequest";
pub(crate) const REQUIRES_CHARGING: &str = "requiresCharging";
pub(crate) const REQUIRES_DEVICE_IDLE: &str = "requiresDeviceIdle";
pub(crate) const REQUIRES_BATTERY_NOT_LOW: &str = "requiresBatteryNotLow";
pub(crate) const REQUIRES_STORAGE_NOT_LOW: &str = "requiresStorageNotLow";
pub(crate) const PERSISTED: &str = "persisted";
pub(crate) const EXPEDITED: &str = "expedited";
pub(crate) const IS_PERIODIC: &str = "isPeriodic";
pub(crate) const MIN_LATENCY_MILLIS: &str = "minLatencyMillis";
pub(crate) const MAX_EXECUTION_DELAY_MILLIS: &str = "maxExecutionDelayMillis";
pub(crate) const INTERVAL_MILLIS: &str = "intervalMillis";
pub(crate) const FLEX_MILLIS: &str = "flexMillis";
pub(crate) const INITIAL_BACKOFF_MILLIS: &str = "initialBackoffMillis";
pub(crate) const BACKOFF_POLICY: &str = "backoffPolicy";
pub(crate) const HAS_LATE_CONSTRAINT: &str = "hasLateConstraint";
pub(crate) const TRACE_TAG: &str = "traceTag";

const FIELD_TYPES: &[(&str, &str)] = &[
    (JOB_ID, "I"),
    (SERVICE, COMPONENT_NAME),
    (EXTRAS, PERSISTABLE_BUNDLE),
    (NETWORK_TYPE, "I"),
    (NETWORK_REQUEST_FIELD, NETWORK_REQUEST),
    (REQUIRES_CHARGING, "Z"),
    (REQUIRES_DEVICE_IDLE, "Z"),
    (REQUIRES_BATTERY_NOT_LOW, "Z"),
    (REQUIRES_STORAGE_NOT_LOW, "Z"),
    (PERSISTED, "Z"),
    (EXPEDITED, "Z"),
    (IS_PERIODIC, "Z"),
    (HAS_LATE_CONSTRAINT, "Z"),
    (MIN_LATENCY_MILLIS, "J"),
    (MAX_EXECUTION_DELAY_MILLIS, "J"),
    (INTERVAL_MILLIS, "J"),
    (FLEX_MILLIS, "J"),
    (INITIAL_BACKOFF_MILLIS, "J"),
    (BACKOFF_POLICY, "I"),
    (TRACE_TAG, "Ljava/lang/String;"),
];

pub(crate) fn job_field(class_descriptor: &str, name: &str) -> DexFieldId {
    let type_descriptor = FIELD_TYPES
        .iter()
        .find(|(field_name, _)| *field_name == name)
        .map_or("I", |(_, type_descriptor)| *type_descriptor);
    DexFieldId {
        class_descriptor: class_descriptor.to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

// cite: frameworks-base JobInfo.java#JobInfo, Builder, NETWORK_TYPE_NONE, NETWORK_TYPE_ANY, NETWORK_TYPE_UNMETERED, NETWORK_TYPE_NOT_ROAMING, NETWORK_TYPE_CELLULAR, BACKOFF_POLICY_LINEAR, BACKOFF_POLICY_EXPONENTIAL, DEFAULT_INITIAL_BACKOFF_MILLIS, MIN_PERIODIC_INTERVAL_MILLIS
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: JOB_INFO,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec::int("NETWORK_TYPE_NONE", NETWORK_TYPE_NONE),
            StaticFieldSpec::int("NETWORK_TYPE_ANY", NETWORK_TYPE_ANY),
            StaticFieldSpec::int("NETWORK_TYPE_UNMETERED", NETWORK_TYPE_UNMETERED),
            StaticFieldSpec::int("NETWORK_TYPE_NOT_ROAMING", NETWORK_TYPE_NOT_ROAMING),
            StaticFieldSpec::int("NETWORK_TYPE_CELLULAR", NETWORK_TYPE_CELLULAR),
            StaticFieldSpec::int("BACKOFF_POLICY_LINEAR", BACKOFF_POLICY_LINEAR),
            StaticFieldSpec::int("BACKOFF_POLICY_EXPONENTIAL", BACKOFF_POLICY_EXPONENTIAL),
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getId",
                proto: "()I",
                handler: get_id,
            },
            MethodSpec {
                name: "getService",
                proto: "()Landroid/content/ComponentName;",
                handler: get_service,
            },
            MethodSpec {
                name: "getExtras",
                proto: "()Landroid/os/PersistableBundle;",
                handler: get_extras,
            },
            MethodSpec {
                name: "getNetworkType",
                proto: "()I",
                handler: get_network_type,
            },
            MethodSpec {
                name: "getRequiredNetwork",
                proto: "()Landroid/net/NetworkRequest;",
                handler: get_required_network,
            },
            MethodSpec {
                name: "isRequireCharging",
                proto: "()Z",
                handler: is_require_charging,
            },
            MethodSpec {
                name: "isRequireDeviceIdle",
                proto: "()Z",
                handler: is_require_device_idle,
            },
            MethodSpec {
                name: "isRequireBatteryNotLow",
                proto: "()Z",
                handler: is_require_battery_not_low,
            },
            MethodSpec {
                name: "isRequireStorageNotLow",
                proto: "()Z",
                handler: is_require_storage_not_low,
            },
            MethodSpec {
                name: "isPersisted",
                proto: "()Z",
                handler: is_persisted,
            },
            MethodSpec {
                name: "isExpedited",
                proto: "()Z",
                handler: is_expedited,
            },
            MethodSpec {
                name: "isPeriodic",
                proto: "()Z",
                handler: is_periodic,
            },
            MethodSpec {
                name: "getMinLatencyMillis",
                proto: "()J",
                handler: get_min_latency,
            },
            MethodSpec {
                name: "getMaxExecutionDelayMillis",
                proto: "()J",
                handler: get_max_execution_delay,
            },
            MethodSpec {
                name: "getIntervalMillis",
                proto: "()J",
                handler: get_interval,
            },
            MethodSpec {
                name: "getFlexMillis",
                proto: "()J",
                handler: get_flex,
            },
            MethodSpec {
                name: "getInitialBackoffMillis",
                proto: "()J",
                handler: get_initial_backoff,
            },
            MethodSpec {
                name: "getBackoffPolicy",
                proto: "()I",
                handler: get_backoff_policy,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: JOB_INFO_BUILDER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL | ACC_STATIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(ILandroid/content/ComponentName;)V",
                handler: builder_init,
            },
            MethodSpec {
                name: "setExtras",
                proto: "(Landroid/os/PersistableBundle;)Landroid/app/job/JobInfo$Builder;",
                handler: set_extras,
            },
            MethodSpec {
                name: "setRequiredNetworkType",
                proto: "(I)Landroid/app/job/JobInfo$Builder;",
                handler: set_required_network_type,
            },
            MethodSpec {
                name: "setRequiredNetwork",
                proto: "(Landroid/net/NetworkRequest;)Landroid/app/job/JobInfo$Builder;",
                handler: set_required_network,
            },
            MethodSpec {
                name: "setRequiresCharging",
                proto: "(Z)Landroid/app/job/JobInfo$Builder;",
                handler: set_requires_charging,
            },
            MethodSpec {
                name: "setRequiresDeviceIdle",
                proto: "(Z)Landroid/app/job/JobInfo$Builder;",
                handler: set_requires_device_idle,
            },
            MethodSpec {
                name: "setRequiresBatteryNotLow",
                proto: "(Z)Landroid/app/job/JobInfo$Builder;",
                handler: set_requires_battery_not_low,
            },
            MethodSpec {
                name: "setRequiresStorageNotLow",
                proto: "(Z)Landroid/app/job/JobInfo$Builder;",
                handler: set_requires_storage_not_low,
            },
            MethodSpec {
                name: "setPersisted",
                proto: "(Z)Landroid/app/job/JobInfo$Builder;",
                handler: set_persisted,
            },
            MethodSpec {
                name: "setTraceTag",
                proto: "(Ljava/lang/String;)Landroid/app/job/JobInfo$Builder;",
                handler: set_trace_tag,
            },
            MethodSpec {
                name: "setExpedited",
                proto: "(Z)Landroid/app/job/JobInfo$Builder;",
                handler: set_expedited,
            },
            MethodSpec {
                name: "setMinimumLatency",
                proto: "(J)Landroid/app/job/JobInfo$Builder;",
                handler: set_minimum_latency,
            },
            MethodSpec {
                name: "setOverrideDeadline",
                proto: "(J)Landroid/app/job/JobInfo$Builder;",
                handler: set_override_deadline,
            },
            MethodSpec {
                name: "setPeriodic",
                proto: "(J)Landroid/app/job/JobInfo$Builder;",
                handler: set_periodic,
            },
            MethodSpec {
                name: "setPeriodic",
                proto: "(JJ)Landroid/app/job/JobInfo$Builder;",
                handler: set_periodic,
            },
            MethodSpec {
                name: "setBackoffCriteria",
                proto: "(JI)Landroid/app/job/JobInfo$Builder;",
                handler: set_backoff_criteria,
            },
            MethodSpec {
                name: "build",
                proto: "()Landroid/app/job/JobInfo;",
                handler: build,
            },
        ],
    },
];

fn write(call: &FrameworkCall<'_>, object: &DexValue, class: &str, name: &str, value: DexValue) {
    call.vm()
        .write_stored_instance_field(object, &job_field(class, name), value);
}

pub(crate) fn read(
    vm: &dyn crate::framework::vm::FrameworkVm,
    object: &DexValue,
    class: &str,
    name: &str,
) -> Option<DexValue> {
    vm.read_stored_instance_field(object, &job_field(class, name))
}

pub(crate) fn read_job_info(
    vm: &dyn crate::framework::vm::FrameworkVm,
    info: &DexValue,
    name: &str,
) -> Option<DexValue> {
    read(vm, info, JOB_INFO, name)
}

pub(crate) fn read_job_info_long(
    vm: &dyn crate::framework::vm::FrameworkVm,
    info: &DexValue,
    name: &str,
) -> i64 {
    match read_job_info(vm, info, name) {
        Some(DexValue::Long(value)) => value,
        _ => 0,
    }
}

pub(crate) fn read_job_info_flag(
    vm: &dyn crate::framework::vm::FrameworkVm,
    info: &DexValue,
    name: &str,
) -> bool {
    matches!(read_job_info(vm, info, name), Some(DexValue::Int(value)) if value != 0)
}

pub(crate) fn read_job_info_int(
    vm: &dyn crate::framework::vm::FrameworkVm,
    info: &DexValue,
    name: &str,
) -> i32 {
    match read_job_info(vm, info, name) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    }
}

fn builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(builder), Some(DexValue::Int(job_id)), Some(service)) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let write = |name: &str, value: DexValue| write(call, builder, JOB_INFO_BUILDER, name, value);
    write(JOB_ID, DexValue::Int(*job_id));
    write(SERVICE, service.clone());
    write(EXTRAS, DexValue::Null);
    write(NETWORK_TYPE, DexValue::Int(NETWORK_TYPE_NONE));
    write(NETWORK_REQUEST_FIELD, DexValue::Null);
    for flag in [
        REQUIRES_CHARGING,
        REQUIRES_DEVICE_IDLE,
        REQUIRES_BATTERY_NOT_LOW,
        REQUIRES_STORAGE_NOT_LOW,
        PERSISTED,
        EXPEDITED,
        IS_PERIODIC,
        HAS_LATE_CONSTRAINT,
    ] {
        write(flag, DexValue::Int(0));
    }
    for duration in [
        MIN_LATENCY_MILLIS,
        MAX_EXECUTION_DELAY_MILLIS,
        INTERVAL_MILLIS,
        FLEX_MILLIS,
    ] {
        write(duration, DexValue::Long(0));
    }
    write(
        INITIAL_BACKOFF_MILLIS,
        DexValue::Long(DEFAULT_INITIAL_BACKOFF_MILLIS),
    );
    write(BACKOFF_POLICY, DexValue::Int(BACKOFF_POLICY_EXPONENTIAL));
    Ok(Some(DexExecutionResult::Void))
}

fn set_field(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let (Some(builder), Some(value)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    write(call, builder, JOB_INFO_BUILDER, name, value.clone());
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn set_extras(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, EXTRAS)
}

fn set_required_network_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: frameworks-base JobInfo.java#setRequiredNetworkType
    let (Some(builder), Some(DexValue::Int(_))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        NETWORK_REQUEST_FIELD,
        DexValue::Null,
    );
    set_field(call, NETWORK_TYPE)
}

fn set_required_network(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: frameworks-base JobInfo.java#setRequiredNetwork
    let Some(builder) = call.arg(0) else {
        return Ok(None);
    };
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        NETWORK_TYPE,
        DexValue::Int(NETWORK_TYPE_NONE),
    );
    set_field(call, NETWORK_REQUEST_FIELD)
}

fn set_requires_charging(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, REQUIRES_CHARGING)
}

fn set_requires_device_idle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, REQUIRES_DEVICE_IDLE)
}

fn set_requires_battery_not_low(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_field(call, REQUIRES_BATTERY_NOT_LOW)
}

fn set_requires_storage_not_low(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_field(call, REQUIRES_STORAGE_NOT_LOW)
}

fn set_persisted(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, PERSISTED)
}

// cite: frameworks-base JobInfo.java#setTraceTag
fn set_trace_tag(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, TRACE_TAG)
}

fn set_expedited(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, EXPEDITED)
}

fn set_minimum_latency(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_field(call, MIN_LATENCY_MILLIS)
}

fn set_override_deadline(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: frameworks-base JobInfo.java#setOverrideDeadline, hasLateConstraint
    let Some(builder) = call.arg(0).cloned() else {
        return Ok(None);
    };
    write(
        call,
        &builder,
        JOB_INFO_BUILDER,
        HAS_LATE_CONSTRAINT,
        DexValue::Int(1),
    );
    set_field(call, MAX_EXECUTION_DELAY_MILLIS)
}

// cite: art interpreter_common.h#DoCall
fn logical_arg<'a>(call: &FrameworkCall<'a>, position: usize) -> Option<&'a DexValue> {
    let parameters = &call.method().proto.parameters;
    let wide = |descriptor: &String| descriptor == "J" || descriptor == "D";
    let slots: usize = parameters.iter().map(|d| if wide(d) { 2 } else { 1 }).sum();
    let args = call.args()?;
    if args.len() != 1 + slots {
        return args.get(1 + position);
    }
    let offset: usize = parameters[..position]
        .iter()
        .map(|d| if wide(d) { 2 } else { 1 })
        .sum();
    args.get(1 + offset)
}

fn set_periodic(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: frameworks-base JobInfo.java#setPeriodic, getMinPeriodMillis, getMinFlexMillis
    let (Some(builder), Some(DexValue::Long(requested_interval))) = (call.arg(0), call.arg(1))
    else {
        return Ok(None);
    };
    let requested_flex = match logical_arg(call, 1) {
        Some(DexValue::Long(flex)) => *flex,
        _ => *requested_interval,
    };
    let interval = (*requested_interval).max(MIN_PERIODIC_INTERVAL_MILLIS);
    let minimum_flex =
        (interval * PERIODIC_FLEX_FRACTION_PERCENT / 100).max(MIN_PERIODIC_FLEX_MILLIS);
    let flex = requested_flex.max(minimum_flex).min(interval);
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        IS_PERIODIC,
        DexValue::Int(1),
    );
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        INTERVAL_MILLIS,
        DexValue::Long(interval),
    );
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        FLEX_MILLIS,
        DexValue::Long(flex),
    );
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn set_backoff_criteria(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: frameworks-base JobInfo.java#setBackoffCriteria, getMinBackoffMillis
    let (Some(builder), Some(DexValue::Long(initial)), Some(policy @ DexValue::Int(_))) =
        (call.arg(0), call.arg(1), logical_arg(call, 1))
    else {
        return Ok(None);
    };
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        INITIAL_BACKOFF_MILLIS,
        DexValue::Long(*initial),
    );
    write(
        call,
        builder,
        JOB_INFO_BUILDER,
        BACKOFF_POLICY,
        policy.clone(),
    );
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(builder) = call.arg(0) else {
        return Ok(None);
    };
    // cite: frameworks-base JobInfo.java#build
    let periodic = matches!(
        read(call.vm(), builder, JOB_INFO_BUILDER, IS_PERIODIC),
        Some(DexValue::Int(flag)) if flag != 0
    );
    if periodic {
        for name in [MAX_EXECUTION_DELAY_MILLIS, MIN_LATENCY_MILLIS] {
            if matches!(
                read(call.vm(), builder, JOB_INFO_BUILDER, name),
                Some(DexValue::Long(value)) if value != 0
            ) {
                return Ok(Some(DexExecutionResult::Throw(
                    call.alloc_object("Ljava/lang/IllegalArgumentException;"),
                )));
            }
        }
    }
    let info = call.alloc_object(JOB_INFO);
    for (name, _) in FIELD_TYPES {
        if let Some(value) = read(call.vm(), builder, JOB_INFO_BUILDER, name) {
            write(call, &info, JOB_INFO, name, value);
        }
    }
    if matches!(
        read(call.vm(), &info, JOB_INFO, EXTRAS),
        None | Some(DexValue::Null)
    ) {
        // cite: frameworks-base JobInfo.java#JobInfo
        let empty = call.alloc_object(PERSISTABLE_BUNDLE);
        write(call, &info, JOB_INFO, EXTRAS, empty);
    }
    Ok(Some(DexExecutionResult::Value(info)))
}

fn getter(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(value) = read_job_info(call.vm(), receiver, name) else {
        return Ok(None);
    };
    Ok(Some(match value {
        DexValue::Int(value) => DexExecutionResult::Int(value),
        other => DexExecutionResult::Value(other),
    }))
}

macro_rules! getters {
    ($($function:ident => $field:ident),* $(,)?) => {
        $(fn $function(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
            getter(call, $field)
        })*
    };
}

getters! {
    get_id => JOB_ID,
    get_service => SERVICE,
    get_extras => EXTRAS,
    get_network_type => NETWORK_TYPE,
    get_required_network => NETWORK_REQUEST_FIELD,
    is_require_charging => REQUIRES_CHARGING,
    is_require_device_idle => REQUIRES_DEVICE_IDLE,
    is_require_battery_not_low => REQUIRES_BATTERY_NOT_LOW,
    is_require_storage_not_low => REQUIRES_STORAGE_NOT_LOW,
    is_persisted => PERSISTED,
    is_expedited => EXPEDITED,
    is_periodic => IS_PERIODIC,
    get_min_latency => MIN_LATENCY_MILLIS,
    get_max_execution_delay => MAX_EXECUTION_DELAY_MILLIS,
    get_interval => INTERVAL_MILLIS,
    get_flex => FLEX_MILLIS,
    get_initial_backoff => INITIAL_BACKOFF_MILLIS,
    get_backoff_policy => BACKOFF_POLICY,
}
