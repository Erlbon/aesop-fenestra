use std::rc::Rc;
use std::time::Instant;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::content::intent::component_name_class_field;
use crate::framework::state::ScheduledJob;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, ACC_ABSTRACT, ACC_PUBLIC,
};

use super::job_info::{read_job_info, read_job_info_int, JOB_ID, JOB_INFO, SERVICE};
use super::job_runner;
use super::job_service::STOP_REASON_CANCELLED_BY_APP;

pub(crate) const JOB_SCHEDULER: &str = "Landroid/app/job/JobScheduler;";
const RESULT_FAILURE: i32 = 0;
const RESULT_SUCCESS: i32 = 1;

// cite: frameworks-base JobScheduler.java#JobScheduler, RESULT_FAILURE, RESULT_SUCCESS, schedule, cancel, cancelAll, getAllPendingJobs, getPendingJob, forNamespace
// cite: frameworks-base Context.java#JOB_SCHEDULER_SERVICE
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: JOB_SCHEDULER,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_ABSTRACT,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[
        StaticFieldSpec::int("RESULT_FAILURE", RESULT_FAILURE),
        StaticFieldSpec::int("RESULT_SUCCESS", RESULT_SUCCESS),
    ],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "schedule",
            proto: "(Landroid/app/job/JobInfo;)I",
            handler: schedule,
        },
        MethodSpec {
            name: "cancel",
            proto: "(I)V",
            handler: cancel,
        },
        MethodSpec {
            name: "cancelAll",
            proto: "()V",
            handler: cancel_all,
        },
        MethodSpec {
            name: "getAllPendingJobs",
            proto: "()Ljava/util/List;",
            handler: get_all_pending_jobs,
        },
        MethodSpec {
            name: "getPendingJob",
            proto: "(I)Landroid/app/job/JobInfo;",
            handler: get_pending_job,
        },
        MethodSpec {
            name: "forNamespace",
            proto: "(Ljava/lang/String;)Landroid/app/job/JobScheduler;",
            handler: for_namespace,
        },
    ],
}];

fn namespace_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: JOB_SCHEDULER.to_owned(),
        name: "namespace".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    }
}

fn receiver_namespace(call: &FrameworkCall<'_>) -> Option<String> {
    let receiver = call.arg(0)?;
    match call
        .vm()
        .read_stored_instance_field(receiver, &namespace_field())
    {
        Some(DexValue::String(namespace)) => Some(namespace.to_string()),
        _ => None,
    }
}

// cite: frameworks-base JobScheduler.java#forNamespace
// cite: frameworks-base JobSchedulerImpl.java#forNamespace
fn for_namespace(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(namespace)) = call.arg(1) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    };
    if namespace.is_empty() {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let scheduler = call.alloc_object(JOB_SCHEDULER);
    call.vm().write_stored_instance_field(
        &scheduler,
        &namespace_field(),
        DexValue::String(Rc::from(namespace.as_ref())),
    );
    Ok(Some(DexExecutionResult::Value(scheduler)))
}

fn service_class_of(call: &FrameworkCall<'_>, info: &DexValue) -> Option<String> {
    let component = read_job_info(call.vm(), info, SERVICE)?;
    match call
        .vm()
        .read_stored_instance_field(&component, &component_name_class_field())
    {
        Some(DexValue::String(name)) if !name.is_empty() => {
            Some(format!("L{};", name.replace('.', "/")))
        }
        _ => None,
    }
}

// cite: frameworks-base JobSchedulerService.java#JobSchedulerStub, schedule, scheduleAsPackage
fn schedule(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(info) = call.arg(1) else {
        return Ok(None);
    };
    if call.value_class_descriptor(info) != Some(JOB_INFO) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let job_id = read_job_info_int(call.vm(), info, JOB_ID);
    let Some(service_class) = service_class_of(call, info) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    let namespace = receiver_namespace(call);
    let replaced = {
        let mut jobs = call.vm().framework().jobs.borrow_mut();
        jobs.jobs
            .iter()
            .position(|job| job.job_id == job_id && job.namespace == namespace)
            .map(|index| jobs.jobs.remove(index))
    };
    if let Some(previous) = replaced {
        if let Some(parameters) = previous.running {
            job_runner::stop_running_job(
                call.vm(),
                &previous.service_class,
                &parameters,
                STOP_REASON_CANCELLED_BY_APP,
                call.depth() + 1,
            )?;
        }
    }
    call.vm()
        .framework()
        .jobs
        .borrow_mut()
        .jobs
        .push(ScheduledJob {
            job_id,
            namespace,
            info: info.clone(),
            service_class,
            window_start: Instant::now(),
            retry_not_before: None,
            failure_count: 0,
            running: None,
            missing_state_reported: false,
        });
    Ok(Some(DexExecutionResult::Int(RESULT_SUCCESS)))
}

// cite: frameworks-base JobSchedulerService.java#cancelJob, cancelJobsForUid
fn cancel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(job_id)) = call.arg(1) else {
        return Ok(None);
    };
    let namespace = receiver_namespace(call);
    job_runner::cancel_jobs(call.vm(), &namespace, Some(*job_id), call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Void))
}

fn cancel_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let namespace = receiver_namespace(call);
    job_runner::cancel_jobs(call.vm(), &namespace, None, call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base JobSchedulerService.java#getAllPendingJobs
fn get_all_pending_jobs(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let namespace = receiver_namespace(call);
    let infos: Vec<DexValue> = call
        .vm()
        .framework()
        .jobs
        .borrow()
        .jobs
        .iter()
        .filter(|job| job.namespace == namespace)
        .map(|job| job.info.clone())
        .collect();
    let list = crate::framework::javax::net::ssl::values::array_list(call, infos)?;
    Ok(Some(DexExecutionResult::Value(list)))
}

// cite: frameworks-base JobSchedulerService.java#getPendingJob
fn get_pending_job(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(job_id)) = call.arg(1) else {
        return Ok(None);
    };
    let namespace = receiver_namespace(call);
    let info = call
        .vm()
        .framework()
        .jobs
        .borrow()
        .jobs
        .iter()
        .find(|job| job.job_id == *job_id && job.namespace == namespace)
        .map(|job| job.info.clone());
    Ok(Some(DexExecutionResult::Value(
        info.unwrap_or(DexValue::Null),
    )))
}
