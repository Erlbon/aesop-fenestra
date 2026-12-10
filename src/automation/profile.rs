#[cfg(unix)]
use std::mem::MaybeUninit;
#[cfg(target_os = "macos")]
use std::sync::OnceLock;

pub(crate) use crate::dex_interpreter::{
    drain_opcode_step_histogram, reset_opcode_step_histogram, OpcodeStepHistogramEntry,
};

#[derive(Clone, Copy)]
pub(crate) struct AutomationUsageSnapshot {
    pub(crate) user_us: u64,
    pub(crate) system_us: u64,
    pub(crate) instructions: Option<u64>,
    pub(crate) cycles: Option<u64>,
}

#[derive(Clone, Copy)]
pub(crate) struct AutomationUsageDelta {
    pub(crate) user_us: u64,
    pub(crate) system_us: u64,
    pub(crate) instructions: Option<u64>,
    pub(crate) cycles: Option<u64>,
}

impl AutomationUsageSnapshot {
    pub(crate) fn delta_since(self, before: Self) -> AutomationUsageDelta {
        AutomationUsageDelta {
            user_us: self.user_us.saturating_sub(before.user_us),
            system_us: self.system_us.saturating_sub(before.system_us),
            instructions: optional_saturating_sub(self.instructions, before.instructions),
            cycles: optional_saturating_sub(self.cycles, before.cycles),
        }
    }
}

fn optional_saturating_sub(after: Option<u64>, before: Option<u64>) -> Option<u64> {
    match (after, before) {
        (Some(after), Some(before)) => Some(after.saturating_sub(before)),
        _ => None,
    }
}

pub(crate) fn optional_u64_csv_field(value: Option<u64>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

pub(crate) fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

pub(crate) fn format_opcode_step_entries(entries: &[OpcodeStepHistogramEntry]) -> String {
    entries
        .iter()
        .map(|entry| format!("0x{:02x}:{}:{}", entry.opcode, entry.name, entry.count))
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(unix)]
fn capture_getrusage_usage() -> Option<AutomationUsageSnapshot> {
    let mut usage = MaybeUninit::<libc::rusage>::zeroed();
    let result = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    let usage = unsafe { usage.assume_init() };
    Some(AutomationUsageSnapshot {
        user_us: timeval_to_micros(usage.ru_utime),
        system_us: timeval_to_micros(usage.ru_stime),
        instructions: None,
        cycles: None,
    })
}

#[cfg(unix)]
fn timeval_to_micros(value: libc::timeval) -> u64 {
    let seconds = u64::try_from(value.tv_sec).unwrap_or(0);
    let micros = u64::try_from(value.tv_usec).unwrap_or(0);
    seconds.saturating_mul(1_000_000).saturating_add(micros)
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn capture_automation_usage() -> Option<AutomationUsageSnapshot> {
    capture_getrusage_usage()
}

#[cfg(windows)]
pub(crate) fn capture_automation_usage() -> Option<AutomationUsageSnapshot> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    use windows_sys::Win32::System::WindowsProgramming::QueryProcessCycleTime;

    let empty = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut creation = empty;
    let mut exit = empty;
    let mut kernel = empty;
    let mut user = empty;
    let process = unsafe { GetCurrentProcess() };
    let result =
        unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) };
    if result == 0 {
        return None;
    }
    let mut cycles = 0u64;
    let cycles = if unsafe { QueryProcessCycleTime(process, &mut cycles) } != 0 {
        Some(cycles)
    } else {
        None
    };
    Some(AutomationUsageSnapshot {
        user_us: filetime_to_micros(user),
        system_us: filetime_to_micros(kernel),
        instructions: None,
        cycles,
    })
}

#[cfg(windows)]
fn filetime_to_micros(value: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    let ticks = (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime);
    ticks / 10
}

#[cfg(target_os = "macos")]
const RUSAGE_INFO_V4: libc::c_int = 4;

#[cfg(target_os = "macos")]
static MACH_TIMEBASE: OnceLock<Option<MachTimebaseInfo>> = OnceLock::new();

#[cfg(target_os = "macos")]
#[repr(C)]
#[allow(dead_code)]
struct RUsageInfoV4 {
    ri_uuid: [u8; 16],
    ri_user_time: u64,
    ri_system_time: u64,
    ri_pkg_idle_wkups: u64,
    ri_interrupt_wkups: u64,
    ri_pageins: u64,
    ri_wired_size: u64,
    ri_resident_size: u64,
    ri_phys_footprint: u64,
    ri_proc_start_abstime: u64,
    ri_proc_exit_abstime: u64,
    ri_child_user_time: u64,
    ri_child_system_time: u64,
    ri_child_pkg_idle_wkups: u64,
    ri_child_interrupt_wkups: u64,
    ri_child_pageins: u64,
    ri_child_elapsed_abstime: u64,
    ri_diskio_bytesread: u64,
    ri_diskio_byteswritten: u64,
    ri_cpu_time_qos_default: u64,
    ri_cpu_time_qos_maintenance: u64,
    ri_cpu_time_qos_background: u64,
    ri_cpu_time_qos_utility: u64,
    ri_cpu_time_qos_legacy: u64,
    ri_cpu_time_qos_user_initiated: u64,
    ri_cpu_time_qos_user_interactive: u64,
    ri_billed_system_time: u64,
    ri_serviced_system_time: u64,
    ri_logical_writes: u64,
    ri_lifetime_max_phys_footprint: u64,
    ri_instructions: u64,
    ri_cycles: u64,
    ri_billed_energy: u64,
    ri_serviced_energy: u64,
    ri_interval_max_phys_footprint: u64,
    ri_runnable_time: u64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct MachTimebaseInfo {
    numer: u32,
    denom: u32,
}

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_pid_rusage(
        pid: libc::c_int,
        flavor: libc::c_int,
        buffer: *mut libc::c_void,
    ) -> libc::c_int;
    fn mach_timebase_info(info: *mut MachTimebaseInfo) -> libc::c_int;
}

#[cfg(target_os = "macos")]
pub(crate) fn capture_automation_usage() -> Option<AutomationUsageSnapshot> {
    let mut info = MaybeUninit::<RUsageInfoV4>::zeroed();
    let result = unsafe {
        proc_pid_rusage(
            libc::getpid(),
            RUSAGE_INFO_V4,
            info.as_mut_ptr().cast::<libc::c_void>(),
        )
    };
    if result != 0 {
        return capture_getrusage_usage();
    }
    let info = unsafe { info.assume_init() };
    let user_us = mach_ticks_to_micros(info.ri_user_time)?;
    let system_us = mach_ticks_to_micros(info.ri_system_time)?;
    Some(AutomationUsageSnapshot {
        user_us,
        system_us,
        instructions: Some(info.ri_instructions),
        cycles: Some(info.ri_cycles),
    })
}

#[cfg(target_os = "macos")]
fn mach_ticks_to_micros(ticks: u64) -> Option<u64> {
    let timebase = mach_timebase_info_cached()?;
    let nanos = (ticks as u128).saturating_mul(timebase.numer as u128) / timebase.denom as u128;
    Some((nanos / 1_000).min(u64::MAX as u128) as u64)
}

#[cfg(target_os = "macos")]
fn mach_timebase_info_cached() -> Option<MachTimebaseInfo> {
    *MACH_TIMEBASE.get_or_init(|| {
        let mut info = MaybeUninit::<MachTimebaseInfo>::zeroed();
        let result = unsafe { mach_timebase_info(info.as_mut_ptr()) };
        if result != 0 {
            return None;
        }
        let info = unsafe { info.assume_init() };
        if info.denom == 0 {
            return None;
        }
        Some(info)
    })
}
