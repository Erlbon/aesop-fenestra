use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rusqlite::types::Value;

use super::super::*;
use super::android_net_connectivity::{host, wifi_with_internet, FakeSource, HostHandle};
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::framework::android::app::job::job_runner::{
    battery_is_low, pump_jobs, storage_is_low, HostPower,
};
use crate::framework::vm::FrameworkVm;
use crate::host_network::{ConnectivityLevel, CostHint, HostNetwork, LinkKind};

const JOB_INFO: &str = "Landroid/app/job/JobInfo;";
const BUILDER: &str = "Landroid/app/job/JobInfo$Builder;";
const SCHEDULER: &str = "Landroid/app/job/JobScheduler;";
const JOB_SERVICE: &str = "Landroid/app/job/JobService;";
const JOB_PARAMETERS: &str = "Landroid/app/job/JobParameters;";
const COMPONENT: &str = "Landroid/content/ComponentName;";
const STRING: &str = "Ljava/lang/String;";
const RUNNING_JOB: &str = "Ltest/RunningJob;";
const QUICK_JOB: &str = "Ltest/QuickJob;";

const NETWORK_TYPE_ANY: i32 = 1;
const NETWORK_TYPE_UNMETERED: i32 = 2;
const BACKOFF_POLICY_EXPONENTIAL: i32 = 1;
const STOP_REASON_CANCELLED_BY_APP: i32 = 1;
const STOP_REASON_CONSTRAINT_CONNECTIVITY: i32 = 7;
const MIN_PERIODIC_INTERVAL_MILLIS: i64 = 900_000;
const MIN_PERIODIC_FLEX_MILLIS: i64 = 300_000;

fn text(value: &str) -> DexValue {
    DexValue::String(Rc::from(value))
}

fn wide(value: i64) -> [DexValue; 2] {
    [DexValue::Long(value), DexValue::Long(value)]
}

fn guest_job_service(descriptor: &'static str, keeps_running: bool) -> Vec<u8> {
    let record = |code: i8| {
        vec![
            Op::Sget(0, "order"),
            Op::MulLit8(0, 0, 10),
            Op::AddLit8(0, 0, code),
            Op::Sput(0, "order"),
        ]
    };
    let mut start = record(1);
    start.extend([Op::Const4(0, i8::from(keeps_running)), Op::Return(0)]);
    let mut stop = record(2);
    stop.extend([Op::Const4(0, 0), Op::Return(0)]);
    build_dex(&TestClass {
        descriptor,
        superclass: JOB_SERVICE,
        static_fields: &[("order", "I")],
        methods: vec![
            TestMethod {
                name: "<init>",
                return_type: "V",
                parameters: &[],
                constructor: true,
                registers: 1,
                code: vec![Op::InvokeDirectSuperInit(0), Op::ReturnVoid],
            },
            TestMethod {
                name: "onStartJob",
                return_type: "Z",
                parameters: &[JOB_PARAMETERS],
                constructor: false,
                registers: 3,
                code: start,
            },
            TestMethod {
                name: "onStopJob",
                return_type: "Z",
                parameters: &[JOB_PARAMETERS],
                constructor: false,
                registers: 3,
                code: stop,
            },
        ],
    })
}

fn program_with_host(initial: Option<HostNetwork>) -> (DexProgram, HostHandle) {
    let files = [
        crate::dex::parse_dex_file("running.dex", guest_job_service(RUNNING_JOB, true))
            .expect("running job DEX should parse"),
        crate::dex::parse_dex_file("quick.dex", guest_job_service(QUICK_JOB, false))
            .expect("quick job DEX should parse"),
    ];
    let program = DexProgram::new(files.into());
    let network = Rc::new(RefCell::new(Ok(initial)));
    let generation = Rc::new(Cell::new(1));
    program.framework().connectivity.borrow_mut().source = Some(Box::new(FakeSource {
        network: network.clone(),
        generation: generation.clone(),
    }));
    (
        program,
        HostHandle {
            network,
            generation,
        },
    )
}

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> Option<DexExecutionResult> {
    program.invoke_method(
        &test_method(class, name, return_type, parameters),
        Some(&test_invocation(arguments)),
    )
}

fn value_of(result: Option<DexExecutionResult>) -> DexValue {
    match result {
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("expected a value result, got {other:?}"),
    }
}

fn int_of(result: Option<DexExecutionResult>) -> i32 {
    match result {
        Some(DexExecutionResult::Int(value)) => value,
        other => panic!("expected an int result, got {other:?}"),
    }
}

fn long_of(result: Option<DexExecutionResult>) -> i64 {
    match value_of(result) {
        DexValue::Long(value) => value,
        other => panic!("expected a long value, got {other:?}"),
    }
}

fn thrown_class(result: Option<DexExecutionResult>) -> String {
    match result {
        Some(DexExecutionResult::Throw(exception)) => value_class_descriptor(&exception)
            .expect("class")
            .to_owned(),
        other => panic!("expected a thrown exception, got {other:?}"),
    }
}

fn component(program: &DexProgram, class_name: &str) -> DexValue {
    let component = program.allocate_object(COMPONENT.to_owned());
    invoke(
        program,
        COMPONENT,
        "<init>",
        "V",
        &[STRING, STRING],
        vec![component.clone(), text("test.pkg"), text(class_name)],
    );
    component
}

fn builder(program: &DexProgram, job_id: i32, service: &str) -> DexValue {
    let builder = program.allocate_object(BUILDER.to_owned());
    invoke(
        program,
        BUILDER,
        "<init>",
        "V",
        &["I", COMPONENT],
        vec![
            builder.clone(),
            DexValue::Int(job_id),
            component(program, service),
        ],
    );
    builder
}

fn configure(program: &DexProgram, builder: &DexValue, name: &str, parameter: &str, argument: i64) {
    let mut arguments = vec![builder.clone()];
    match parameter {
        "J" => arguments.extend(wide(argument)),
        _ => arguments.push(DexValue::Int(argument as i32)),
    }
    value_of(invoke(
        program,
        BUILDER,
        name,
        BUILDER,
        &[parameter],
        arguments,
    ));
}

fn build(program: &DexProgram, builder: &DexValue) -> Option<DexExecutionResult> {
    invoke(
        program,
        BUILDER,
        "build",
        JOB_INFO,
        &[],
        vec![builder.clone()],
    )
}

fn info(program: &DexProgram, builder: &DexValue) -> DexValue {
    value_of(build(program, builder))
}

fn job_info_with(
    program: &DexProgram,
    job_id: i32,
    service: &str,
    settings: &[(&str, &str, i64)],
) -> DexValue {
    let job_builder = builder(program, job_id, service);
    for (name, parameter, argument) in settings {
        configure(program, &job_builder, name, parameter, *argument);
    }
    info(program, &job_builder)
}

fn scheduler(program: &DexProgram) -> DexValue {
    program.allocate_object(SCHEDULER.to_owned())
}

fn schedule_on(program: &DexProgram, scheduler: &DexValue, job_info: &DexValue) -> i32 {
    int_of(invoke(
        program,
        SCHEDULER,
        "schedule",
        "I",
        &[JOB_INFO],
        vec![scheduler.clone(), job_info.clone()],
    ))
}

fn schedule(program: &DexProgram, job_info: &DexValue) -> i32 {
    schedule_on(program, &scheduler(program), job_info)
}

fn pending_count_on(program: &DexProgram, scheduler: &DexValue) -> usize {
    let list = value_of(invoke(
        program,
        SCHEDULER,
        "getAllPendingJobs",
        "Ljava/util/List;",
        &[],
        vec![scheduler.clone()],
    ));
    int_of(invoke(
        program,
        "Ljava/util/List;",
        "size",
        "I",
        &[],
        vec![list],
    )) as usize
}

fn pending_count(program: &DexProgram) -> usize {
    pending_count_on(program, &scheduler(program))
}

fn cancel(program: &DexProgram, job_id: i32) {
    invoke(
        program,
        SCHEDULER,
        "cancel",
        "V",
        &["I"],
        vec![scheduler(program), DexValue::Int(job_id)],
    );
}

fn for_namespace(program: &DexProgram, namespace: &str) -> DexValue {
    value_of(invoke(
        program,
        SCHEDULER,
        "forNamespace",
        SCHEDULER,
        &[STRING],
        vec![scheduler(program), text(namespace)],
    ))
}

fn order_of(program: &DexProgram, class: &str) -> i32 {
    let field = crate::dex::DexFieldId {
        class_descriptor: class.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "order".to_owned(),
    };
    match FrameworkVm::read_static_field(program, &field) {
        Some(DexValue::Int(order)) => order,
        None => 0,
        other => panic!("unexpected order value {other:?}"),
    }
}

fn pump(program: &DexProgram) -> usize {
    pump_jobs(program, 0).expect("pump jobs")
}

fn running_parameters(program: &DexProgram) -> DexValue {
    program
        .framework()
        .jobs
        .borrow()
        .jobs
        .iter()
        .find_map(|job| job.running.clone())
        .expect("a job is running")
}

fn parameter_field(program: &DexProgram, parameters: &DexValue, name: &str) -> Option<DexValue> {
    FrameworkVm::read_stored_instance_field(
        program,
        parameters,
        &crate::dex::DexFieldId {
            class_descriptor: JOB_PARAMETERS.to_owned(),
            type_descriptor: match name {
                "stopReason" | "jobId" => "I".to_owned(),
                "overrideDeadlineExpired" => "Z".to_owned(),
                _ => STRING.to_owned(),
            },
            name: name.to_owned(),
        },
    )
}

fn finish(program: &DexProgram, parameters: &DexValue, reschedule: bool) {
    invoke(
        program,
        JOB_SERVICE,
        "jobFinished",
        "V",
        &[JOB_PARAMETERS, "Z"],
        vec![
            program.allocate_object(RUNNING_JOB.to_owned()),
            parameters.clone(),
            DexValue::Int(i32::from(reschedule)),
        ],
    );
}

fn cellular_metered() -> HostNetwork {
    host(
        30,
        LinkKind::Cellular,
        ConnectivityLevel::InternetAccess,
        CostHint::Variable,
    )
}

#[test]
fn job_info_builder_round_trips_configured_values() {
    // cite: frameworks-base JobInfo.java#Builder, getId, getNetworkType, isRequireCharging, isPersisted, getMinLatencyMillis, getMaxExecutionDelayMillis, getBackoffPolicy
    let program = DexProgram::new(Vec::new());
    let job_info = job_info_with(
        &program,
        7,
        "test.RunningJob",
        &[
            (
                "setRequiredNetworkType",
                "I",
                i64::from(NETWORK_TYPE_UNMETERED),
            ),
            ("setRequiresCharging", "Z", 1),
            ("setPersisted", "Z", 1),
            ("setMinimumLatency", "J", 1_000),
            ("setOverrideDeadline", "J", 5_000),
        ],
    );
    let read = |name: &str, return_type: &str| {
        invoke(
            &program,
            JOB_INFO,
            name,
            return_type,
            &[],
            vec![job_info.clone()],
        )
    };
    assert_eq!(int_of(read("getId", "I")), 7);
    assert_eq!(int_of(read("getNetworkType", "I")), NETWORK_TYPE_UNMETERED);
    assert_eq!(int_of(read("isRequireCharging", "Z")), 1);
    assert_eq!(int_of(read("isPersisted", "Z")), 1);
    assert_eq!(int_of(read("isPeriodic", "Z")), 0);
    assert_eq!(long_of(read("getMinLatencyMillis", "J")), 1_000);
    assert_eq!(long_of(read("getMaxExecutionDelayMillis", "J")), 5_000);
}

#[test]
fn job_info_backoff_criteria_round_trip() {
    // cite: frameworks-base JobInfo.java#setBackoffCriteria, getInitialBackoffMillis, getBackoffPolicy
    let program = DexProgram::new(Vec::new());
    let job_builder = builder(&program, 1, "test.RunningJob");
    let mut arguments = vec![job_builder.clone()];
    arguments.extend(wide(60_000));
    arguments.push(DexValue::Int(BACKOFF_POLICY_EXPONENTIAL));
    value_of(invoke(
        &program,
        BUILDER,
        "setBackoffCriteria",
        BUILDER,
        &["J", "I"],
        arguments,
    ));
    let job_info = info(&program, &job_builder);
    assert_eq!(
        long_of(invoke(
            &program,
            JOB_INFO,
            "getInitialBackoffMillis",
            "J",
            &[],
            vec![job_info.clone()],
        )),
        60_000
    );
    assert_eq!(
        int_of(invoke(
            &program,
            JOB_INFO,
            "getBackoffPolicy",
            "I",
            &[],
            vec![job_info],
        )),
        BACKOFF_POLICY_EXPONENTIAL
    );
}

#[test]
fn job_info_periodic_clamps_interval_and_flex_to_the_platform_minimums() {
    // cite: frameworks-base JobInfo.java#setPeriodic, getMinPeriodMillis, getMinFlexMillis
    let program = DexProgram::new(Vec::new());
    let job_builder = builder(&program, 2, "test.RunningJob");
    let mut arguments = vec![job_builder.clone()];
    arguments.extend(wide(1_000));
    arguments.extend(wide(1_000));
    value_of(invoke(
        &program,
        BUILDER,
        "setPeriodic",
        BUILDER,
        &["J", "J"],
        arguments,
    ));
    let job_info = info(&program, &job_builder);
    let read = |name: &str| invoke(&program, JOB_INFO, name, "J", &[], vec![job_info.clone()]);
    assert_eq!(
        long_of(read("getIntervalMillis")),
        MIN_PERIODIC_INTERVAL_MILLIS
    );
    assert_eq!(long_of(read("getFlexMillis")), MIN_PERIODIC_FLEX_MILLIS);
}

#[test]
fn job_info_build_rejects_periodic_job_with_minimum_latency() {
    // cite: frameworks-base JobInfo.java#build
    let program = DexProgram::new(Vec::new());
    let job_builder = builder(&program, 3, "test.RunningJob");
    let mut arguments = vec![job_builder.clone()];
    arguments.extend(wide(MIN_PERIODIC_INTERVAL_MILLIS));
    value_of(invoke(
        &program,
        BUILDER,
        "setPeriodic",
        BUILDER,
        &["J"],
        arguments,
    ));
    configure(&program, &job_builder, "setMinimumLatency", "J", 1_000);
    assert_eq!(
        thrown_class(build(&program, &job_builder)),
        "Ljava/lang/IllegalArgumentException;"
    );
}

#[test]
fn schedule_replaces_same_id_and_cancel_removes_it() {
    // cite: frameworks-base JobSchedulerService.java#schedule, cancelJob, JobScheduler.java#RESULT_SUCCESS
    let (program, _) = program_with_host(None);
    let first = job_info_with(&program, 1, "test.RunningJob", &[]);
    let second = job_info_with(&program, 1, "test.QuickJob", &[]);
    let other = job_info_with(&program, 2, "test.RunningJob", &[]);
    assert_eq!(schedule(&program, &first), 1);
    assert_eq!(schedule(&program, &second), 1);
    assert_eq!(schedule(&program, &other), 1);
    assert_eq!(pending_count(&program), 2);
    cancel(&program, 1);
    assert_eq!(pending_count(&program), 1);
    invoke(
        &program,
        SCHEDULER,
        "cancelAll",
        "V",
        &[],
        vec![scheduler(&program)],
    );
    assert_eq!(pending_count(&program), 0);
}

#[test]
fn for_namespace_isolates_job_ids_between_namespaces() {
    // cite: frameworks-base JobScheduler.java#forNamespace, getAllPendingJobs
    let (program, _) = program_with_host(None);
    let named = for_namespace(&program, "work");
    let job_info = job_info_with(&program, 1, "test.RunningJob", &[]);
    assert_eq!(schedule(&program, &job_info), 1);
    assert_eq!(schedule_on(&program, &named, &job_info), 1);
    assert_eq!(pending_count(&program), 1);
    assert_eq!(pending_count_on(&program, &named), 1);
    invoke(
        &program,
        SCHEDULER,
        "cancel",
        "V",
        &["I"],
        vec![named.clone(), DexValue::Int(1)],
    );
    assert_eq!(pending_count_on(&program, &named), 0);
    assert_eq!(pending_count(&program), 1);
}

#[test]
fn get_system_service_jobscheduler_returns_the_job_scheduler() {
    // cite: frameworks-base Context.java#JOB_SCHEDULER_SERVICE, SystemServiceRegistry.java#registerService
    let program = DexProgram::new(Vec::new());
    assert_eq!(
        invoke(
            &program,
            "Landroid/content/Context;",
            "getSystemService",
            "Ljava/lang/Object;",
            &[STRING],
            vec![
                DexValue::Reference(Rc::from("context")),
                text("jobscheduler")
            ],
        ),
        Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
            "Landroid/app/job/JobScheduler;:jobscheduler"
        ))))
    );
}

#[test]
fn unconstrained_job_runs_on_start_and_stays_running_until_job_finished() {
    // cite: frameworks-base JobServiceEngine.java#JobHandler, jobFinished, JobParameters.java#getJobId
    let (program, _) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(&program, 5, "test.RunningJob", &[]),
    );
    assert_eq!(pump(&program), 1);
    assert_eq!(order_of(&program, RUNNING_JOB), 1);
    assert_eq!(pump(&program), 0);
    assert_eq!(order_of(&program, RUNNING_JOB), 1);
    let parameters = running_parameters(&program);
    assert_eq!(
        parameter_field(&program, &parameters, "jobId"),
        Some(DexValue::Int(5))
    );
    finish(&program, &parameters, false);
    assert_eq!(pending_count(&program), 0);
}

#[test]
fn job_whose_on_start_job_returns_false_completes_immediately() {
    // cite: frameworks-base JobServiceEngine.java#JobHandler, handleMessage, MSG_EXECUTE_JOB
    let (program, _) = program_with_host(None);
    schedule(&program, &job_info_with(&program, 6, "test.QuickJob", &[]));
    assert_eq!(pump(&program), 1);
    assert_eq!(order_of(&program, QUICK_JOB), 1);
    assert_eq!(pending_count(&program), 0);
}

#[test]
fn job_finished_with_reschedule_waits_for_backoff_before_running_again() {
    // cite: frameworks-base JobSchedulerService.java#getRescheduleJobForFailureLocked, JobInfo.java#DEFAULT_INITIAL_BACKOFF_MILLIS
    let (program, _) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(&program, 8, "test.RunningJob", &[]),
    );
    pump(&program);
    let parameters = running_parameters(&program);
    finish(&program, &parameters, true);
    assert_eq!(pending_count(&program), 1);
    assert_eq!(pump(&program), 0);
    assert_eq!(order_of(&program, RUNNING_JOB), 1);
}

#[test]
fn minimum_latency_holds_the_job_back() {
    // cite: frameworks-base JobStatus.java#getEarliestRunTime, JobInfo.java#getMinLatencyMillis
    let (program, _) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(
            &program,
            9,
            "test.RunningJob",
            &[("setMinimumLatency", "J", 3_600_000)],
        ),
    );
    assert_eq!(pump(&program), 0);
    assert_eq!(order_of(&program, RUNNING_JOB), 0);
    assert_eq!(pending_count(&program), 1);
}

#[test]
fn periodic_job_waits_for_its_flex_window() {
    // cite: frameworks-base JobStatus.java#createFromJobInfo, getEarliestRunTime, JobInfo.java#getFlexMillis
    let (program, _) = program_with_host(None);
    let job_builder = builder(&program, 10, "test.RunningJob");
    let mut arguments = vec![job_builder.clone()];
    arguments.extend(wide(3_600_000));
    arguments.extend(wide(MIN_PERIODIC_FLEX_MILLIS));
    value_of(invoke(
        &program,
        BUILDER,
        "setPeriodic",
        BUILDER,
        &["J", "J"],
        arguments,
    ));
    schedule(&program, &info(&program, &job_builder));
    assert_eq!(pump(&program), 0);
    assert_eq!(order_of(&program, RUNNING_JOB), 0);
}

#[test]
fn network_constrained_job_waits_for_a_real_connected_network() {
    // cite: frameworks-base ConnectivityController.java#isSatisfied, JobInfo.java#NETWORK_TYPE_ANY
    let (program, host_handle) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(
            &program,
            11,
            "test.RunningJob",
            &[("setRequiredNetworkType", "I", i64::from(NETWORK_TYPE_ANY))],
        ),
    );
    assert_eq!(pump(&program), 0);
    assert_eq!(order_of(&program, RUNNING_JOB), 0);
    host_handle.set(Some(wifi_with_internet()));
    assert_eq!(pump(&program), 1);
    assert_eq!(order_of(&program, RUNNING_JOB), 1);
}

#[test]
fn unmetered_job_does_not_run_on_a_metered_network() {
    // cite: frameworks-base ConnectivityController.java#isSatisfied, JobInfo.java#NETWORK_TYPE_UNMETERED
    let (program, host_handle) = program_with_host(Some(cellular_metered()));
    schedule(
        &program,
        &job_info_with(
            &program,
            12,
            "test.RunningJob",
            &[(
                "setRequiredNetworkType",
                "I",
                i64::from(NETWORK_TYPE_UNMETERED),
            )],
        ),
    );
    assert_eq!(pump(&program), 0);
    host_handle.set(Some(wifi_with_internet()));
    assert_eq!(pump(&program), 1);
}

#[test]
fn running_job_is_stopped_with_connectivity_reason_when_the_network_goes_away() {
    // cite: frameworks-base JobServiceContext.java#cancelExecutingJobLocked, JobParameters.java#STOP_REASON_CONSTRAINT_CONNECTIVITY
    let (program, host_handle) = program_with_host(Some(wifi_with_internet()));
    schedule(
        &program,
        &job_info_with(
            &program,
            13,
            "test.RunningJob",
            &[("setRequiredNetworkType", "I", i64::from(NETWORK_TYPE_ANY))],
        ),
    );
    pump(&program);
    let parameters = running_parameters(&program);
    host_handle.set(None);
    pump(&program);
    assert_eq!(order_of(&program, RUNNING_JOB), 12);
    assert_eq!(
        parameter_field(&program, &parameters, "stopReason"),
        Some(DexValue::Int(STOP_REASON_CONSTRAINT_CONNECTIVITY))
    );
}

#[test]
fn override_deadline_runs_the_job_without_its_network_and_flags_the_expiry() {
    // cite: frameworks-base JobStatus.java#isConstraintsSatisfied, JobParameters.java#isOverrideDeadlineExpired
    let (program, _) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(
            &program,
            14,
            "test.RunningJob",
            &[
                ("setRequiredNetworkType", "I", i64::from(NETWORK_TYPE_ANY)),
                ("setOverrideDeadline", "J", 0),
            ],
        ),
    );
    assert_eq!(pump(&program), 1);
    let parameters = running_parameters(&program);
    assert_eq!(
        parameter_field(&program, &parameters, "overrideDeadlineExpired"),
        Some(DexValue::Int(1))
    );
}

#[test]
fn cancelling_a_running_job_stops_it_with_the_cancelled_by_app_reason() {
    // cite: frameworks-base JobSchedulerService.java#cancelJob, JobParameters.java#STOP_REASON_CANCELLED_BY_APP
    let (program, _) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(&program, 15, "test.RunningJob", &[]),
    );
    pump(&program);
    let parameters = running_parameters(&program);
    cancel(&program, 15);
    assert_eq!(order_of(&program, RUNNING_JOB), 12);
    assert_eq!(
        parameter_field(&program, &parameters, "stopReason"),
        Some(DexValue::Int(STOP_REASON_CANCELLED_BY_APP))
    );
    assert_eq!(pending_count(&program), 0);
}

#[test]
fn unmodelled_idle_constraint_blocks_the_job_and_is_recorded_as_missing() {
    // cite: frameworks-base BrightnessIdleJob.java#setRequiresDeviceIdle
    let (program, _) = program_with_host(None);
    schedule(
        &program,
        &job_info_with(
            &program,
            16,
            "test.RunningJob",
            &[("setRequiresDeviceIdle", "Z", 1)],
        ),
    );
    assert_eq!(pump(&program), 0);
    assert_eq!(order_of(&program, RUNNING_JOB), 0);
    assert!(crate::missing::recorded_entries()
        .iter()
        .any(|entry| entry.primitive == "JobScheduler constraint device idle"));
}

// cite: frameworks-base config.xml#config_lowBatteryWarningLevel
// cite: frameworks-base StorageManager.java#getStorageLowBytes
#[test]
fn battery_is_low_at_twenty_percent_unplugged_and_storage_at_five_percent_or_half_a_gigabyte() {
    let battery = |plugged_in, battery_percent| {
        battery_is_low(HostPower {
            plugged_in,
            battery_percent,
        })
    };
    assert!(battery(false, Some(20)));
    assert!(!battery(false, Some(21)));
    assert!(!battery(true, Some(5)));
    assert!(!battery(false, None));

    const MEBIBYTE: u64 = 1 << 20;
    assert!(storage_is_low(2_000 * MEBIBYTE, 99 * MEBIBYTE));
    assert!(!storage_is_low(2_000 * MEBIBYTE, 101 * MEBIBYTE));
    assert!(storage_is_low(500_000 * MEBIBYTE, 499 * MEBIBYTE));
    assert!(!storage_is_low(500_000 * MEBIBYTE, 501 * MEBIBYTE));
}

#[test]
fn persistable_bundle_stores_and_returns_values() {
    // cite: frameworks-base PersistableBundle.java#PersistableBundle, BaseBundle.java#putString, getString
    let program = DexProgram::new(Vec::new());
    let bundle = program.allocate_object("Landroid/os/PersistableBundle;".to_owned());
    invoke(
        &program,
        "Landroid/os/PersistableBundle;",
        "<init>",
        "V",
        &[],
        vec![bundle.clone()],
    );
    invoke(
        &program,
        "Landroid/os/BaseBundle;",
        "putString",
        "V",
        &[STRING, STRING],
        vec![bundle.clone(), text("key"), text("value")],
    );
    assert_eq!(
        value_of(invoke(
            &program,
            "Landroid/os/BaseBundle;",
            "getString",
            STRING,
            &[STRING],
            vec![bundle, text("key")],
        )),
        text("value")
    );
}

#[test]
fn component_enabled_setting_round_trips_and_defaults_to_default_state() {
    // cite: frameworks-base PackageManager.java#setComponentEnabledSetting, getComponentEnabledSetting, COMPONENT_ENABLED_STATE_DEFAULT, COMPONENT_ENABLED_STATE_DISABLED
    let program = DexProgram::new(Vec::new());
    let manager = program.allocate_object("Landroid/content/pm/PackageManager;".to_owned());
    let target = component(&program, "test.Receiver");
    let read = || {
        int_of(invoke(
            &program,
            "Landroid/content/pm/PackageManager;",
            "getComponentEnabledSetting",
            "I",
            &[COMPONENT],
            vec![manager.clone(), target.clone()],
        ))
    };
    assert_eq!(read(), 0);
    invoke(
        &program,
        "Landroid/content/pm/PackageManager;",
        "setComponentEnabledSetting",
        "V",
        &[COMPONENT, "I", "I"],
        vec![
            manager.clone(),
            target.clone(),
            DexValue::Int(2),
            DexValue::Int(1),
        ],
    );
    assert_eq!(read(), 2);
}

#[test]
fn sqlite_blob_values_round_trip_through_bind_and_cursor_rows() {
    // cite: frameworks-base SQLiteProgram.java#bindBlob, CursorWindow.java#getBlob
    let program = DexProgram::new(Vec::new());
    let database = DexValue::Reference(Rc::from("database"));
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-job-blob-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    program
        .fw()
        .register_sqlite_database_path(&database, &directory.join("blob.db"))
        .unwrap();
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "CREATE TABLE data (payload BLOB)",
            &[],
        ),
        Some(())
    );
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "INSERT INTO data VALUES (?)",
            &[Value::Blob(vec![1, 2, 255])],
        ),
        Some(())
    );
    let cursor = program
        .fw()
        .sqlite_raw_query_result(&database, "SELECT payload FROM data", &[])
        .expect("query runs");
    let payload = cursor.rows[0][0].clone();
    assert_eq!(
        program.array_to_vec(&payload),
        Some(vec![DexValue::Int(1), DexValue::Int(2), DexValue::Int(-1)])
    );
    std::fs::remove_dir_all(&directory).ok();
}

const PACKAGE_MANAGER: &str = "Landroid/content/pm/PackageManager;";
const PACKAGE_INFO: &str = "Landroid/content/pm/PackageInfo;";
const SIGNATURE: &str = "Landroid/content/pm/Signature;";
const GET_SIGNATURES: i32 = 0x40;
const GET_SIGNING_CERTIFICATES: i32 = 0x0800_0000;

pub(super) fn installed_package(
    name: &str,
    version_code: &str,
    certificate: &[u8],
    directory: &std::path::Path,
) -> crate::install::InstalledPackageArtifact {
    let source_apk = directory.join(format!("{name}.apk"));
    std::fs::write(
        &source_apk,
        crate::apk_signature::signed_apk_bytes(certificate),
    )
    .unwrap();
    crate::install::InstalledPackageArtifact {
        version_name: Some("2.5".to_owned()),
        version_code: Some(version_code.to_owned()),
        package_name: name.to_owned(),
        uid: None,
        launch_activity: String::new(),
        source_apk,
        source_size: 0,
        source_modified_unix_millis: 0,
        entry_count: 0,
        dex_files: Vec::new(),
        dex_metadata: Vec::new(),
        resource_table_summary: None,
        resource_files: Vec::new(),
        native_abi_names: Vec::new(),
        selected_guest_abi: None,
        native_libraries: Vec::new(),
        android_system_libraries: Vec::new(),
        missing_native_libraries: Vec::new(),
    }
}

fn package_info(
    program: &DexProgram,
    manager: &DexValue,
    name: &str,
    flags: i32,
) -> Option<DexExecutionResult> {
    invoke(
        program,
        PACKAGE_MANAGER,
        "getPackageInfo",
        PACKAGE_INFO,
        &[STRING, "I"],
        vec![
            manager.clone(),
            DexValue::String(Rc::from(name)),
            DexValue::Int(flags),
        ],
    )
}

fn info_field(
    program: &DexProgram,
    info: &DexValue,
    name: &str,
    type_descriptor: &str,
) -> DexValue {
    program
        .read_stored_instance_field(
            info,
            &DexFieldId {
                class_descriptor: PACKAGE_INFO.to_owned(),
                name: name.to_owned(),
                type_descriptor: type_descriptor.to_owned(),
            },
        )
        .unwrap_or_else(|| panic!("PackageInfo.{name} was not set"))
}

fn signature_bytes(program: &DexProgram, signature: &DexValue) -> Vec<DexValue> {
    let bytes = value_of(invoke(
        program,
        SIGNATURE,
        "toByteArray",
        "[B",
        &[],
        vec![signature.clone()],
    ));
    program.array_to_vec(&bytes).expect("byte array")
}

// cite: frameworks-base PackageManager.java#getPackageInfo, GET_SIGNATURES
// cite: frameworks-base PackageInfo.java#signatures, versionCode, versionName
// cite: frameworks-base Signature.java#toByteArray, equals
#[test]
fn get_package_info_answers_other_installed_packages_with_version_and_signature() {
    let directory = std::env::temp_dir().join(format!("aesopfenestra-pm-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let certificate = b"certificate-one";
    let mut program = DexProgram::new(Vec::new());
    program.installed_packages = vec![
        installed_package("com.example.other", "7", certificate, &directory),
        installed_package("com.example.third", "8", b"certificate-two", &directory),
    ];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());

    let info = value_of(package_info(
        &program,
        &manager,
        "com.example.other",
        GET_SIGNATURES,
    ));
    assert_eq!(
        info_field(&program, &info, "packageName", STRING),
        DexValue::String(Rc::from("com.example.other"))
    );
    assert_eq!(
        info_field(&program, &info, "versionCode", "I"),
        DexValue::Int(7)
    );
    assert_eq!(
        info_field(&program, &info, "versionName", STRING),
        DexValue::String(Rc::from("2.5"))
    );
    let signatures = info_field(
        &program,
        &info,
        "signatures",
        "[Landroid/content/pm/Signature;",
    );
    let signatures = program.array_to_vec(&signatures).expect("signatures array");
    assert_eq!(signatures.len(), 1);
    let expected: Vec<DexValue> = certificate
        .iter()
        .map(|byte| DexValue::Int(i32::from(*byte as i8)))
        .collect();
    assert_eq!(signature_bytes(&program, &signatures[0]), expected);

    let third = value_of(package_info(
        &program,
        &manager,
        "com.example.third",
        GET_SIGNATURES,
    ));
    let third = program
        .array_to_vec(&info_field(
            &program,
            &third,
            "signatures",
            "[Landroid/content/pm/Signature;",
        ))
        .expect("signatures array");
    let equals = |left: &DexValue, right: &DexValue| {
        int_of(invoke(
            &program,
            SIGNATURE,
            "equals",
            "Z",
            &["Ljava/lang/Object;"],
            vec![left.clone(), right.clone()],
        ))
    };
    assert_eq!(equals(&signatures[0], &signatures[0]), 1);
    assert_eq!(equals(&signatures[0], &third[0]), 0);

    let without_flag = value_of(package_info(&program, &manager, "com.example.other", 0));
    assert_eq!(
        program.read_stored_instance_field(
            &without_flag,
            &DexFieldId {
                class_descriptor: PACKAGE_INFO.to_owned(),
                name: "signatures".to_owned(),
                type_descriptor: "[Landroid/content/pm/Signature;".to_owned(),
            },
        ),
        None
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base PackageManager.java#getInstalledPackages
// cite: frameworks-base PackageInfo.java#packageName, versionCode
#[test]
fn get_installed_packages_lists_every_installed_package() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-list-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut program = DexProgram::new(Vec::new());
    program.installed_packages = vec![
        installed_package("com.example.other", "7", b"certificate-one", &directory),
        installed_package("com.example.third", "8", b"certificate-two", &directory),
    ];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());

    let list = value_of(invoke(
        &program,
        PACKAGE_MANAGER,
        "getInstalledPackages",
        "Ljava/util/List;",
        &["I"],
        vec![manager, DexValue::Int(0)],
    ));
    let list_call =
        |name: &str, return_type: &str, parameters: &[&str], arguments: Vec<DexValue>| {
            invoke(
                &program,
                "Ljava/util/List;",
                name,
                return_type,
                parameters,
                arguments,
            )
        };
    assert_eq!(int_of(list_call("size", "I", &[], vec![list.clone()])), 2);
    let second = value_of(list_call(
        "get",
        "Ljava/lang/Object;",
        &["I"],
        vec![list, DexValue::Int(1)],
    ));
    assert_eq!(
        info_field(&program, &second, "packageName", STRING),
        DexValue::String(Rc::from("com.example.third"))
    );
    assert_eq!(
        info_field(&program, &second, "versionCode", "I"),
        DexValue::Int(8)
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base ApplicationPackageManager.java#getApplicationInfo
// cite: frameworks-base ApplicationInfo.java#sourceDir, dataDir
#[test]
fn get_application_info_describes_another_installed_package_and_throws_for_an_absent_one() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-info-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut program = DexProgram::new(Vec::new());
    program.installed_packages = vec![installed_package(
        "com.example.other",
        "7",
        b"certificate-one",
        &directory,
    )];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());
    let info_of = |name: &str| {
        on(
            &program,
            &manager,
            "getApplicationInfo(Ljava/lang/String;I)Landroid/content/pm/ApplicationInfo;",
            &[DexValue::String(Rc::from(name)), DexValue::Int(0)],
        )
    };

    let info = returned(info_of("com.example.other"));
    let field = |class_descriptor: &str, name: &str| {
        program
            .read_stored_instance_field(
                &info,
                &DexFieldId {
                    class_descriptor: class_descriptor.to_owned(),
                    type_descriptor: STRING.to_owned(),
                    name: name.to_owned(),
                },
            )
            .and_then(|value| program.fw().string_text(&value))
    };
    assert_eq!(
        field("Landroid/content/pm/PackageItemInfo;", "packageName").as_deref(),
        Some("com.example.other")
    );
    assert!(field("Landroid/content/pm/ApplicationInfo;", "dataDir")
        .is_some_and(|path| path.ends_with("/com.example.other")));
    assert_eq!(
        thrown_class(info_of("com.example.absent")),
        "Landroid/content/pm/PackageManager$NameNotFoundException;"
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base ApplicationPackageManager.java#getLaunchIntentForPackage
// cite: frameworks-base Intent.java#ACTION_MAIN, FLAG_ACTIVITY_NEW_TASK
#[test]
fn get_launch_intent_for_package_targets_the_installed_launcher_activity() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-launch-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut program = DexProgram::new(Vec::new());
    let mut installed = installed_package("com.example.other", "7", b"c", &directory);
    installed.launch_activity = "com.example.other.Main".to_owned();
    program.installed_packages = vec![installed];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());
    let launch_intent = |name: &str| {
        value_of(invoke(
            &program,
            PACKAGE_MANAGER,
            "getLaunchIntentForPackage",
            "Landroid/content/Intent;",
            &[STRING],
            vec![manager.clone(), DexValue::String(Rc::from(name))],
        ))
    };

    assert_eq!(launch_intent("com.example.absent"), DexValue::Null);

    let intent = launch_intent("com.example.other");
    let intent_call = |name: &str, return_type: &str| {
        invoke(
            &program,
            "Landroid/content/Intent;",
            name,
            return_type,
            &[],
            vec![intent.clone()],
        )
    };
    assert_eq!(
        value_of(intent_call("getAction", STRING)),
        DexValue::String(Rc::from("android.intent.action.MAIN"))
    );
    assert_eq!(
        value_of(intent_call("getPackage", STRING)),
        DexValue::String(Rc::from("com.example.other"))
    );
    assert_eq!(int_of(intent_call("getFlags", "I")), 0x1000_0000);
    let component = value_of(intent_call(
        "getComponent",
        "Landroid/content/ComponentName;",
    ));
    assert_eq!(
        value_of(invoke(
            &program,
            "Landroid/content/ComponentName;",
            "getClassName",
            STRING,
            &[],
            vec![component],
        )),
        DexValue::String(Rc::from("com.example.other.Main"))
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base Instrumentation.java#execStartActivity
// cite: frameworks-base ApplicationPackageManager.java#getLaunchIntentForPackage
#[test]
fn start_activity_for_another_installed_package_enqueues_a_package_launch() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-start-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut program = DexProgram::new(Vec::new());
    program.package_name = Some("com.example.own".to_owned());
    let mut installed = installed_package("com.example.other", "7", b"c", &directory);
    installed.launch_activity = "com.example.other.Main".to_owned();
    program.installed_packages = vec![installed];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());
    let intent = value_of(invoke(
        &program,
        PACKAGE_MANAGER,
        "getLaunchIntentForPackage",
        "Landroid/content/Intent;",
        &[STRING],
        vec![manager, DexValue::String(Rc::from("com.example.other"))],
    ));
    let activity = program.allocate_object("Lcom/example/own/Main;".to_owned());

    program
        .fw()
        .start_activity_from_intent(&test_invocation(vec![activity, intent]), None)
        .expect("startActivity for an installed package should enqueue a launch");

    assert_eq!(
        program.take_host_actions(),
        vec![DexHostAction::LaunchPackage {
            package_name: "com.example.other".to_owned()
        }]
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base PackageManager.java#getPackageInfo, GET_SIGNING_CERTIFICATES, NameNotFoundException
#[test]
fn get_package_info_rejects_unknown_packages_and_reports_signing_info_as_missing() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-missing-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut program = DexProgram::new(Vec::new());
    program.installed_packages = vec![installed_package(
        "com.example.other",
        "7",
        b"c",
        &directory,
    )];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());

    match package_info(&program, &manager, "com.example.absent", 0) {
        Some(DexExecutionResult::Throw(exception)) => assert!(program.value_matches_type(
            &exception,
            "Landroid/content/pm/PackageManager$NameNotFoundException;"
        )),
        other => panic!("expected NameNotFoundException, got {other:?}"),
    }
    assert_eq!(
        package_info(
            &program,
            &manager,
            "com.example.other",
            GET_SIGNING_CERTIFICATES
        ),
        None
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base Process.java#myUid
// cite: frameworks-base Binder.java#getCallingUid
// cite: frameworks-base PackageManager.java#getPackagesForUid
// cite: frameworks-base ApplicationInfo.java#uid
#[test]
fn package_uid_drives_my_uid_calling_uid_packages_for_uid_and_application_info() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-uid-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut own = installed_package("com.example.own", "1", b"a", &directory);
    own.uid = Some(10003);
    let mut other = installed_package("com.example.other", "1", b"b", &directory);
    other.uid = Some(10004);
    let mut program = DexProgram::new(Vec::new());
    program.package_name = Some("com.example.own".to_owned());
    program.installed_packages = vec![own, other];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());

    assert_eq!(
        int_of(invoke(
            &program,
            "Landroid/os/Process;",
            "myUid",
            "I",
            &[],
            vec![]
        )),
        10003
    );
    assert_eq!(
        int_of(invoke(
            &program,
            "Landroid/os/Binder;",
            "getCallingUid",
            "I",
            &[],
            vec![]
        )),
        10003
    );
    let packages_for = |uid: i32| {
        value_of(invoke(
            &program,
            PACKAGE_MANAGER,
            "getPackagesForUid",
            "[Ljava/lang/String;",
            &["I"],
            vec![manager.clone(), DexValue::Int(uid)],
        ))
    };
    let names = program.array_to_vec(&packages_for(10004)).expect("names");
    assert_eq!(names, vec![DexValue::String(Rc::from("com.example.other"))]);
    assert_eq!(packages_for(10099), DexValue::Null);

    let info = value_of(invoke(
        &program,
        PACKAGE_MANAGER,
        "getApplicationInfo",
        "Landroid/content/pm/ApplicationInfo;",
        &[STRING, "I"],
        vec![
            manager,
            DexValue::String(Rc::from("com.example.own")),
            DexValue::Int(0),
        ],
    ));
    assert_eq!(
        program.read_stored_instance_field(
            &info,
            &DexFieldId {
                class_descriptor: "Landroid/content/pm/ApplicationInfo;".to_owned(),
                name: "uid".to_owned(),
                type_descriptor: "I".to_owned(),
            },
        ),
        Some(DexValue::Int(10003))
    );
    std::fs::remove_dir_all(&directory).ok();
}

// cite: frameworks-base PackageInfo.java#getLongVersionCode, composeLongVersionCode
#[test]
fn package_info_long_version_code_composes_major_and_minor() {
    let directory =
        std::env::temp_dir().join(format!("aesopfenestra-pm-long-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut program = DexProgram::new(Vec::new());
    program.installed_packages = vec![installed_package(
        "com.example.other",
        "4294967295",
        b"c",
        &directory,
    )];
    let manager = program.allocate_object(PACKAGE_MANAGER.to_owned());
    let info = value_of(package_info(&program, &manager, "com.example.other", 0));
    assert_eq!(
        info_field(&program, &info, "versionCode", "I"),
        DexValue::Int(-1)
    );
    assert_eq!(
        long_of(invoke(
            &program,
            PACKAGE_INFO,
            "getLongVersionCode",
            "J",
            &[],
            vec![info]
        )),
        4_294_967_295
    );
    std::fs::remove_dir_all(&directory).ok();
}
