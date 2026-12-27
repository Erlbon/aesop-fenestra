use std::time::{Duration, Instant};

use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::{FenestraError, Result};
use crate::external_storage::ExternalStorageAccess;
use crate::framework::android::app::service::{ensure_service_instance, ServiceCreateResult};
use crate::framework::android::net::capabilities::{
    bits_of, host_network_bits, satisfies, NET_CAPABILITY_INTERNET, NET_CAPABILITY_NOT_METERED,
    NET_CAPABILITY_NOT_ROAMING, NET_CAPABILITY_VALIDATED, TRANSPORT_CELLULAR,
};
use crate::framework::android::net::host_state::{default_network, network_object, read_bits};
use crate::framework::android::net::network_request::NETWORK_REQUEST;
use crate::framework::state::NetworkBits;
use crate::framework::vm::FrameworkVm;
use crate::guest_filesystem::PrivateStorageKind;

use super::job_info::{
    read_job_info, read_job_info_flag, read_job_info_int, read_job_info_long, BACKOFF_POLICY,
    EXTRAS, FLEX_MILLIS, HAS_LATE_CONSTRAINT, INITIAL_BACKOFF_MILLIS, INTERVAL_MILLIS, IS_PERIODIC,
    MAX_EXECUTION_DELAY_MILLIS, MIN_LATENCY_MILLIS, NETWORK_REQUEST_FIELD, NETWORK_TYPE,
    NETWORK_TYPE_ANY, NETWORK_TYPE_CELLULAR, NETWORK_TYPE_NONE, NETWORK_TYPE_NOT_ROAMING,
    NETWORK_TYPE_UNMETERED, REQUIRES_BATTERY_NOT_LOW, REQUIRES_CHARGING, REQUIRES_DEVICE_IDLE,
    REQUIRES_STORAGE_NOT_LOW,
};
use super::job_service::{
    parameter_field, JOB_PARAMETERS, PARAMETER_DEADLINE_EXPIRED, PARAMETER_EXTRAS,
    PARAMETER_JOB_ID, PARAMETER_NAMESPACE, PARAMETER_NETWORK, PARAMETER_STOP_REASON,
    STOP_REASON_CANCELLED_BY_APP, STOP_REASON_CONSTRAINT_CONNECTIVITY,
};

const BACKOFF_POLICY_LINEAR: i32 = 0;
const MAX_BACKOFF_DELAY: Duration = Duration::from_secs(5 * 60 * 60);

struct Readiness {
    ready: bool,
    constraints_satisfied: bool,
    deadline_expired: bool,
    network: Option<u32>,
    unmodelled: Vec<&'static str>,
}

fn millis(value: i64) -> Duration {
    Duration::from_millis(value.max(0) as u64)
}

fn type_request(network_type: i32) -> Option<(NetworkBits, bool)> {
    let internet = [NET_CAPABILITY_INTERNET, NET_CAPABILITY_VALIDATED];
    let wanted = |extra: &[i32], transports: u64| NetworkBits {
        capabilities: bits_of(&internet) | bits_of(extra),
        transports,
    };
    match network_type {
        NETWORK_TYPE_ANY => Some((wanted(&[], 0), false)),
        NETWORK_TYPE_UNMETERED => Some((wanted(&[NET_CAPABILITY_NOT_METERED], 0), false)),
        NETWORK_TYPE_NOT_ROAMING => Some((wanted(&[NET_CAPABILITY_NOT_ROAMING], 0), false)),
        NETWORK_TYPE_CELLULAR => Some((wanted(&[], bits_of(&[TRANSPORT_CELLULAR])), true)),
        _ => None,
    }
}

// cite: frameworks-base JobInfo.java#setRequiredNetworkType, setRequiredNetwork
// cite: frameworks-base ConnectivityController.java#isSatisfied
fn network_constraint(
    vm: &dyn FrameworkVm,
    info: &DexValue,
    offered: Option<(u32, NetworkBits)>,
) -> (bool, Option<u32>) {
    if let Some(request) = read_job_info(vm, info, NETWORK_REQUEST_FIELD) {
        if !matches!(request, DexValue::Null) {
            let Some(wanted) = read_bits(vm, &request, NETWORK_REQUEST) else {
                return (false, None);
            };
            return match offered {
                Some((interface, bits)) if satisfies(wanted, bits) => (true, Some(interface)),
                _ => (false, None),
            };
        }
    }
    let network_type = read_job_info_int(vm, info, NETWORK_TYPE);
    if network_type == NETWORK_TYPE_NONE {
        return (true, None);
    }
    let Some((wanted, must_be_metered)) = type_request(network_type) else {
        let _ = FenestraError::new(format!(
            "JobInfo network type {network_type} is not modelled\nnext missing primitive: JobInfo network type {network_type}"
        ));
        return (false, None);
    };
    match offered {
        Some((interface, bits))
            if satisfies(wanted, bits)
                && (!must_be_metered
                    || bits.capabilities & bits_of(&[NET_CAPABILITY_NOT_METERED]) == 0) =>
        {
            (true, Some(interface))
        }
        _ => (false, None),
    }
}

#[derive(Clone, Copy)]
pub(crate) struct HostPower {
    pub(crate) plugged_in: bool,
    pub(crate) battery_percent: Option<u8>,
}

#[cfg(windows)]
fn host_power() -> Option<HostPower> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    const AC_ONLINE: u8 = 1;
    const AC_UNKNOWN: u8 = 255;

    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 || status.ACLineStatus == AC_UNKNOWN {
        return None;
    }
    Some(HostPower {
        plugged_in: status.ACLineStatus == AC_ONLINE,
        battery_percent: (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent),
    })
}

#[cfg(not(windows))]
fn host_power() -> Option<HostPower> {
    None
}

// cite: frameworks-base BatteryService.java#shouldSendBatteryLowLocked, mLowBatteryWarningLevel
// cite: frameworks-base config.xml#config_lowBatteryWarningLevel
pub(crate) fn battery_is_low(power: HostPower) -> bool {
    const LOW_BATTERY_WARNING_LEVEL: u8 = 20;
    !power.plugged_in
        && power
            .battery_percent
            .is_some_and(|percent| percent <= LOW_BATTERY_WARNING_LEVEL)
}

// cite: frameworks-base DeviceStorageMonitorService.java#checkLow
// cite: frameworks-base StorageManager.java#getStorageLowBytes, DEFAULT_STORAGE_THRESHOLD_PERCENT_LOW, DEFAULT_THRESHOLD_MAX_BYTES
pub(crate) fn storage_is_low(total_bytes: u64, usable_bytes: u64) -> bool {
    const LOW_PERCENT: u64 = 5;
    const MOST_LOW_BYTES: u64 = 500 << 20;
    usable_bytes < (total_bytes / 100 * LOW_PERCENT).min(MOST_LOW_BYTES)
}

// cite: frameworks-base DeviceStorageMonitorService.java#LOW_CHECK_INTERVAL
fn host_storage_is_low(vm: &dyn FrameworkVm, now: Instant) -> Option<bool> {
    const CHECK_INTERVAL: Duration = Duration::from_secs(60);
    if let Some((checked_at, is_low)) = vm.framework().jobs.borrow().storage_checked {
        if now.saturating_duration_since(checked_at) < CHECK_INTERVAL {
            return Some(is_low);
        }
    }
    let data = vm
        .guest_filesystem()?
        .private_guest_path(PrivateStorageKind::CredentialProtected, "");
    let stats = vm
        .resolved_guest_path(&data, ExternalStorageAccess::Read)?
        .volume_stats()
        .ok()?;
    let bytes = |blocks: u64| blocks * stats.block_size;
    let is_low = storage_is_low(bytes(stats.total_blocks), bytes(stats.available_blocks));
    vm.framework().jobs.borrow_mut().storage_checked = Some((now, is_low));
    Some(is_low)
}

// cite: frameworks-base JobStatus.java#isReady, isConstraintsSatisfied, hasDeadlineConstraint, hasTimingDelayConstraint
fn evaluate(
    vm: &dyn FrameworkVm,
    info: &DexValue,
    window_start: Instant,
    retry_not_before: Option<Instant>,
    now: Instant,
) -> Readiness {
    let periodic = read_job_info_flag(vm, info, IS_PERIODIC);
    let (earliest, latest) = if periodic {
        let interval = millis(read_job_info_long(vm, info, INTERVAL_MILLIS));
        let flex = millis(read_job_info_long(vm, info, FLEX_MILLIS));
        (
            window_start + interval.saturating_sub(flex),
            Some(window_start + interval),
        )
    } else {
        // cite: frameworks-base JobInfo.java#hasLateConstraint
        // cite: frameworks-base JobStatus.java#getLatestRunTimeElapsed
        let delay = read_job_info_long(vm, info, MAX_EXECUTION_DELAY_MILLIS);
        (
            window_start + millis(read_job_info_long(vm, info, MIN_LATENCY_MILLIS)),
            read_job_info_flag(vm, info, HAS_LATE_CONSTRAINT).then(|| window_start + millis(delay)),
        )
    };
    let backing_off = retry_not_before.is_some_and(|until| now < until);
    let deadline_expired = !backing_off && latest.is_some_and(|latest| now >= latest);

    let offered = default_network(vm)
        .ok()
        .flatten()
        .map(|network| (network.interface_index, host_network_bits(&network)));
    let (network_ok, network) = network_constraint(vm, info, offered);
    let mut unmodelled = Vec::new();
    let mut constraints_satisfied = network_ok;
    let constraints: [(&str, &str, &dyn Fn() -> Option<bool>); 4] = [
        (REQUIRES_CHARGING, "charging", &|| {
            host_power().map(|power| power.plugged_in)
        }),
        (REQUIRES_DEVICE_IDLE, "device idle", &|| None),
        (REQUIRES_BATTERY_NOT_LOW, "battery not low", &|| {
            host_power().map(|power| !battery_is_low(power))
        }),
        (REQUIRES_STORAGE_NOT_LOW, "storage not low", &|| {
            host_storage_is_low(vm, now).map(|is_low| !is_low)
        }),
    ];
    for (field, name, host_state) in constraints {
        if !read_job_info_flag(vm, info, field) {
            continue;
        }
        let state = host_state();
        if state.is_none() {
            unmodelled.push(name);
        }
        constraints_satisfied &= state == Some(true);
    }
    let ready = !backing_off && (deadline_expired || (now >= earliest && constraints_satisfied));
    Readiness {
        ready,
        constraints_satisfied,
        deadline_expired,
        network,
        unmodelled,
    }
}

fn truthy(result: &DexExecutionResult) -> bool {
    matches!(
        result,
        DexExecutionResult::Int(value) | DexExecutionResult::Value(DexValue::Int(value))
            if *value != 0
    )
}

fn service_method(service_class: &str, name: &str) -> DexMethodId {
    DexMethodId {
        class_descriptor: service_class.to_owned(),
        name: name.to_owned(),
        proto: DexProto {
            shorty: "ZL".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![JOB_PARAMETERS.to_owned()],
        },
    }
}

fn call_service(
    vm: &dyn FrameworkVm,
    service_class: &str,
    name: &str,
    parameters: &DexValue,
    depth: usize,
) -> Result<bool> {
    let instance = vm
        .framework()
        .app
        .borrow()
        .services
        .get(service_class)
        .map(|service| service.instance.clone());
    let Some(instance) = instance else {
        return Ok(false);
    };
    let method = service_method(service_class, name);
    let Some(resolved) = vm.resolve_exact_method_in_class_hierarchy(service_class, &method)? else {
        return Err(FenestraError::new(format!(
            "{service_class}.{name} is not implemented by the job service\nnext missing primitive: method {service_class}.{name}(Landroid/app/job/JobParameters;)Z"
        )));
    };
    let result = vm.execute_method(
        None,
        &resolved,
        Some(&[instance, parameters.clone()]),
        depth,
    )?;
    if matches!(result, DexExecutionResult::Throw(_)) {
        return Err(FenestraError::new(format!(
            "{service_class}.{name} threw an uncaught guest exception"
        )));
    }
    Ok(truthy(&result))
}

fn write_parameter(vm: &dyn FrameworkVm, parameters: &DexValue, name: &str, value: DexValue) {
    vm.write_stored_instance_field(parameters, &parameter_field(name), value);
}

// cite: frameworks-base JobServiceContext.java#executeRunnableJob, JobParameters
fn new_parameters(
    vm: &dyn FrameworkVm,
    namespace: &Option<String>,
    job_id: i32,
    info: &DexValue,
    readiness: &Readiness,
) -> DexValue {
    let parameters = vm.allocate_object(JOB_PARAMETERS.to_owned());
    write_parameter(vm, &parameters, PARAMETER_JOB_ID, DexValue::Int(job_id));
    write_parameter(
        vm,
        &parameters,
        PARAMETER_NAMESPACE,
        namespace.as_deref().map_or(DexValue::Null, |namespace| {
            DexValue::String(std::rc::Rc::from(namespace))
        }),
    );
    let extras = read_job_info(vm, info, EXTRAS).unwrap_or(DexValue::Null);
    write_parameter(vm, &parameters, PARAMETER_EXTRAS, extras);
    let network = readiness
        .network
        .map_or(DexValue::Null, |interface| network_object(vm, interface));
    write_parameter(vm, &parameters, PARAMETER_NETWORK, network);
    write_parameter(
        vm,
        &parameters,
        PARAMETER_DEADLINE_EXPIRED,
        DexValue::Int(i32::from(
            readiness.deadline_expired && !readiness.constraints_satisfied,
        )),
    );
    write_parameter(vm, &parameters, PARAMETER_STOP_REASON, DexValue::Int(0));
    parameters
}

fn backoff(info: &DexValue, vm: &dyn FrameworkVm, failures: u32) -> Duration {
    let initial = millis(read_job_info_long(vm, info, INITIAL_BACKOFF_MILLIS));
    let delay = if read_job_info_int(vm, info, BACKOFF_POLICY) == BACKOFF_POLICY_LINEAR {
        initial.saturating_mul(failures)
    } else {
        initial.saturating_mul(1u32 << (failures - 1).min(20))
    };
    delay.min(MAX_BACKOFF_DELAY)
}

// cite: frameworks-base JobSchedulerService.java#getRescheduleJobForFailureLocked, getRescheduleJobForPeriodic
fn complete_job(
    vm: &dyn FrameworkVm,
    namespace: &Option<String>,
    job_id: i32,
    wants_reschedule: bool,
) {
    let now = Instant::now();
    let mut state = vm.framework().jobs.borrow_mut();
    let Some(index) = state
        .jobs
        .iter()
        .position(|job| job.job_id == job_id && &job.namespace == namespace)
    else {
        return;
    };
    if state.jobs[index].running.is_none() {
        return;
    }
    let periodic = read_job_info_flag(vm, &state.jobs[index].info, IS_PERIODIC);
    let interval = millis(read_job_info_long(
        vm,
        &state.jobs[index].info,
        INTERVAL_MILLIS,
    ));
    state.jobs[index].running = None;
    if wants_reschedule {
        let failures = state.jobs[index].failure_count + 1;
        let delay = backoff(&state.jobs[index].info, vm, failures);
        state.jobs[index].failure_count = failures;
        state.jobs[index].retry_not_before = Some(now + delay);
    } else if periodic {
        let job = &mut state.jobs[index];
        let next = job.window_start + interval;
        job.window_start = if now >= next + interval { now } else { next };
        job.failure_count = 0;
        job.retry_not_before = None;
    } else {
        state.jobs.remove(index);
    }
}

pub(crate) fn finish_job(
    vm: &dyn FrameworkVm,
    parameters: &DexValue,
    wants_reschedule: bool,
) -> Result<()> {
    let Some(DexValue::Int(job_id)) =
        vm.read_stored_instance_field(parameters, &parameter_field(PARAMETER_JOB_ID))
    else {
        return Ok(());
    };
    let namespace =
        match vm.read_stored_instance_field(parameters, &parameter_field(PARAMETER_NAMESPACE)) {
            Some(DexValue::String(namespace)) => Some(namespace.to_string()),
            _ => None,
        };
    complete_job(vm, &namespace, job_id, wants_reschedule);
    Ok(())
}

pub(crate) fn stop_running_job(
    vm: &dyn FrameworkVm,
    service_class: &str,
    parameters: &DexValue,
    reason: i32,
    depth: usize,
) -> Result<bool> {
    write_parameter(vm, parameters, PARAMETER_STOP_REASON, DexValue::Int(reason));
    call_service(vm, service_class, "onStopJob", parameters, depth)
}

// cite: frameworks-base JobSchedulerService.java#cancelJob, JobServiceContext.java#cancelExecutingJobLocked
pub(crate) fn cancel_jobs(
    vm: &dyn FrameworkVm,
    namespace: &Option<String>,
    job_id: Option<i32>,
    depth: usize,
) -> Result<()> {
    let removed: Vec<_> = {
        let mut state = vm.framework().jobs.borrow_mut();
        let mut removed = Vec::new();
        let mut index = 0;
        while index < state.jobs.len() {
            if &state.jobs[index].namespace == namespace
                && job_id.is_none_or(|id| id == state.jobs[index].job_id)
            {
                removed.push(state.jobs.remove(index));
            } else {
                index += 1;
            }
        }
        removed
    };
    for job in removed {
        if let Some(parameters) = job.running {
            stop_running_job(
                vm,
                &job.service_class,
                &parameters,
                STOP_REASON_CANCELLED_BY_APP,
                depth,
            )?;
        }
    }
    Ok(())
}

fn start_job(
    vm: &dyn FrameworkVm,
    namespace: &Option<String>,
    job_id: i32,
    service_class: &str,
    info: &DexValue,
    readiness: &Readiness,
    depth: usize,
) -> Result<()> {
    let application = vm.application_value();
    match ensure_service_instance(vm, &application, service_class, depth)? {
        ServiceCreateResult::Ready(_) => {}
        ServiceCreateResult::NotFound => {
            vm.framework()
                .jobs
                .borrow_mut()
                .jobs
                .retain(|job| !(job.job_id == job_id && &job.namespace == namespace));
            return Err(FenestraError::new(format!(
                "job service {service_class} cannot be instantiated\nnext missing primitive: class {service_class}"
            )));
        }
        ServiceCreateResult::Thrown(_) => {
            vm.framework()
                .jobs
                .borrow_mut()
                .jobs
                .retain(|job| !(job.job_id == job_id && &job.namespace == namespace));
            return Err(FenestraError::new(format!(
                "{service_class} threw from its constructor or onCreate"
            )));
        }
    }
    let parameters = new_parameters(vm, namespace, job_id, info, readiness);
    {
        let mut state = vm.framework().jobs.borrow_mut();
        let Some(job) = state
            .jobs
            .iter_mut()
            .find(|job| job.job_id == job_id && &job.namespace == namespace)
        else {
            return Ok(());
        };
        job.running = Some(parameters.clone());
    }
    // cite: frameworks-base JobServiceEngine.java#JobHandler, handleMessage, MSG_EXECUTE_JOB
    let still_running = call_service(vm, service_class, "onStartJob", &parameters, depth)?;
    if !still_running {
        complete_job(vm, namespace, job_id, false);
    }
    Ok(())
}

// cite: frameworks-base JobSchedulerService.java#maybeRunPendingJobsLocked
pub(crate) fn pump_jobs(vm: &dyn FrameworkVm, depth: usize) -> Result<usize> {
    let snapshot: Vec<_> = vm
        .framework()
        .jobs
        .borrow()
        .jobs
        .iter()
        .map(|job| {
            (
                job.job_id,
                job.namespace.clone(),
                job.service_class.clone(),
                job.info.clone(),
                job.window_start,
                job.retry_not_before,
                job.running.clone(),
                job.missing_state_reported,
            )
        })
        .collect();
    let now = Instant::now();
    let mut acted = 0;
    for (job_id, namespace, service_class, info, window_start, retry, running, reported) in snapshot
    {
        let readiness = evaluate(vm, &info, window_start, retry, now);
        if !readiness.unmodelled.is_empty() && !reported {
            for name in &readiness.unmodelled {
                let _ = FenestraError::new(format!(
                    "job {job_id} requires {name} but the host {name} state is not read\nnext missing primitive: JobScheduler constraint {name}"
                ));
            }
            if let Some(job) = vm
                .framework()
                .jobs
                .borrow_mut()
                .jobs
                .iter_mut()
                .find(|job| job.job_id == job_id && job.namespace == namespace)
            {
                job.missing_state_reported = true;
            }
        }
        match running {
            Some(parameters) => {
                if !readiness.constraints_satisfied && !readiness.deadline_expired {
                    let reschedule = stop_running_job(
                        vm,
                        &service_class,
                        &parameters,
                        STOP_REASON_CONSTRAINT_CONNECTIVITY,
                        depth,
                    )?;
                    complete_job(vm, &namespace, job_id, reschedule);
                    acted += 1;
                }
            }
            None if readiness.ready => {
                start_job(
                    vm,
                    &namespace,
                    job_id,
                    &service_class,
                    &info,
                    &readiness,
                    depth,
                )?;
                acted += 1;
            }
            None => {}
        }
    }
    Ok(acted)
}
