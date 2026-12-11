use std::time::Duration;

use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::framework::FrameworkCall;

const POLL_INTERVAL_NANOS: i64 = 2_000_000;
const MAIN_THREAD_POLL: Duration = Duration::from_millis(1);

pub(crate) enum Attempt<T> {
    Ready(T),
    WouldBlock,
}

pub(crate) enum Driven<T> {
    Ready(T),
    Parked(DexExecutionResult),
}

pub(crate) fn current_thread_key(call: &FrameworkCall<'_>) -> String {
    call.value_identity_key(&call.vm().current_guest_thread())
}

fn current_thread_is_main(call: &FrameworkCall<'_>) -> bool {
    matches!(
        call.vm().current_guest_thread(),
        DexValue::Reference(ref reference) if reference.as_ref() == "Ljava/lang/Thread;:main"
    )
}

// cite: libcore Object.java#wait
// cite: libcore LockSupport.java#parkNanos
pub(crate) fn drive<T>(
    call: &FrameworkCall<'_>,
    mut attempt: impl FnMut() -> Result<Attempt<T>>,
) -> Result<Driven<T>> {
    let on_main = current_thread_is_main(call);
    loop {
        match attempt()? {
            Attempt::Ready(value) => return Ok(Driven::Ready(value)),
            Attempt::WouldBlock if on_main => {
                std::thread::sleep(MAIN_THREAD_POLL);
                let _ = call.vm().pump_pending_threads(call.depth())?;
            }
            Attempt::WouldBlock => {
                return Ok(Driven::Parked(DexExecutionResult::Parked(
                    DexParkedExecution::retry_after_timeout(POLL_INTERVAL_NANOS),
                )));
            }
        }
    }
}
