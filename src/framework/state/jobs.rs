use crate::framework::reachability::{holds, Pass};
use std::time::Instant;

use crate::dex_interpreter::DexValue;

pub(crate) struct ScheduledJob {
    pub(crate) job_id: i32,
    pub(crate) namespace: Option<String>,
    pub(crate) info: DexValue,
    pub(crate) service_class: String,
    pub(crate) window_start: Instant,
    pub(crate) retry_not_before: Option<Instant>,
    pub(crate) failure_count: u32,
    pub(crate) running: Option<DexValue>,
    pub(crate) missing_state_reported: bool,
}

pub(crate) struct JobsState {
    pub(crate) jobs: Vec<ScheduledJob>,
}

impl JobsState {
    pub(crate) fn new() -> Self {
        Self { jobs: Vec::new() }
    }
}

holds!(ScheduledJob {
    info, running;
    job_id, namespace, service_class, window_start, retry_not_before, failure_count,
    missing_state_reported,
});

impl JobsState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self { jobs } = self;
        pass.roots(jobs);
    }
}
