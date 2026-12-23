use std::io;
use std::sync::OnceLock;

pub(crate) const HOST_CLIPBOARD_ENV: &str = "AESOP_FENESTRA_HOST_CLIPBOARD";

const HOST_SUPPORTED: bool = cfg!(any(windows, target_os = "macos"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostClipboardSetting {
    On,
    Off,
    Default,
    Invalid,
}

fn parse_setting(value: Option<&str>) -> HostClipboardSetting {
    match value {
        None => HostClipboardSetting::Default,
        Some("1") => HostClipboardSetting::On,
        Some("0") => HostClipboardSetting::Off,
        Some(_) => HostClipboardSetting::Invalid,
    }
}

fn resolve_enabled(setting: HostClipboardSetting, headless: bool, automated: bool) -> bool {
    match setting {
        HostClipboardSetting::On => true,
        HostClipboardSetting::Off => false,
        HostClipboardSetting::Default | HostClipboardSetting::Invalid => !headless && !automated,
    }
}

fn enabled_from_environment() -> bool {
    let raw = std::env::var(HOST_CLIPBOARD_ENV).ok();
    let setting = parse_setting(raw.as_deref());
    if setting == HostClipboardSetting::Invalid {
        eprintln!(
            "{HOST_CLIPBOARD_ENV} must be 1 or 0; ignoring it\n  value: {}",
            raw.unwrap_or_default()
        );
    }
    let headless = std::env::var_os("AESOP_FENESTRA_HEADLESS").is_some();
    let automated = std::env::var_os("AESOP_FENESTRA_AUTOMATION_SCRIPT").is_some();
    resolve_enabled(setting, headless, automated)
}

fn enabled() -> bool {
    if cfg!(test) || !HOST_SUPPORTED {
        return false;
    }
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(enabled_from_environment)
}

fn report_failure(operation: &str, error: &io::Error) {
    eprintln!("host clipboard {operation} failed\n  error: {error}");
}

pub(crate) fn write_text(text: &str) {
    if !enabled() {
        return;
    }
    if let Err(error) = platform::write_text(text) {
        report_failure("write", &error);
    }
}

pub(crate) fn read_text() -> Option<String> {
    if !enabled() {
        return None;
    }
    match platform::read_text() {
        Ok(text) => Some(text),
        Err(error) => {
            report_failure("read", &error);
            None
        }
    }
}

pub(crate) fn clear() {
    if !enabled() {
        return;
    }
    if let Err(error) = platform::clear() {
        report_failure("clear", &error);
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::io::{self, Write};
    use std::process::{Command, Stdio};

    pub(super) fn write_text(text: &str) -> io::Result<()> {
        let mut child = Command::new("/usr/bin/pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        let status = child.wait()?;
        if !status.success() {
            return Err(io::Error::other(format!("pbcopy exited with {status}")));
        }
        Ok(())
    }

    pub(super) fn read_text() -> io::Result<String> {
        let output = Command::new("/usr/bin/pbpaste").output()?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "pbpaste exited with {}",
                output.status
            )));
        }
        String::from_utf8(output.stdout).map_err(|error| io::Error::other(error.to_string()))
    }

    pub(super) fn clear() -> io::Result<()> {
        write_text("")
    }
}

#[cfg(windows)]
mod platform {
    use std::io;
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

    const OPEN_ATTEMPTS: u32 = 10;
    const OPEN_RETRY_DELAY: Duration = Duration::from_millis(10);

    fn unicode_text_format() -> u32 {
        u32::from(CF_UNICODETEXT)
    }

    pub(super) fn to_clipboard_units(text: &str) -> Vec<u16> {
        let mut host_text = String::with_capacity(text.len() + 1);
        let mut previous = None;
        for ch in text.chars() {
            if ch == '\n' && previous != Some('\r') {
                host_text.push('\r');
            }
            host_text.push(ch);
            previous = Some(ch);
        }
        let mut units: Vec<u16> = host_text.encode_utf16().collect();
        units.push(0);
        units
    }

    pub(super) fn from_clipboard_units(units: &[u16]) -> String {
        let end = units
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end]).replace("\r\n", "\n")
    }

    struct OpenedClipboard;

    impl OpenedClipboard {
        fn open() -> io::Result<Self> {
            let mut last_error = io::Error::other("OpenClipboard was not attempted");
            for attempt in 0..OPEN_ATTEMPTS {
                if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                    return Ok(Self);
                }
                last_error = io::Error::last_os_error();
                if attempt + 1 < OPEN_ATTEMPTS {
                    thread::sleep(OPEN_RETRY_DELAY);
                }
            }
            Err(last_error)
        }

        fn empty(&self) -> io::Result<()> {
            if unsafe { EmptyClipboard() } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for OpenedClipboard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    struct GlobalText {
        handle: HGLOBAL,
    }

    impl GlobalText {
        fn from_units(units: &[u16]) -> io::Result<Self> {
            let byte_len = std::mem::size_of_val(units);
            let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, byte_len) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let memory = Self { handle };
            let data = unsafe { GlobalLock(memory.handle) } as *mut u16;
            if data.is_null() {
                return Err(io::Error::last_os_error());
            }
            unsafe {
                ptr::copy_nonoverlapping(units.as_ptr(), data, units.len());
                GlobalUnlock(memory.handle);
            }
            Ok(memory)
        }

        fn hand_to_clipboard(self) -> io::Result<()> {
            let accepted = unsafe { SetClipboardData(unicode_text_format(), self.handle) };
            if accepted.is_null() {
                return Err(io::Error::last_os_error());
            }
            std::mem::forget(self);
            Ok(())
        }
    }

    impl Drop for GlobalText {
        fn drop(&mut self) {
            unsafe {
                GlobalFree(self.handle);
            }
        }
    }

    pub(super) fn write_text(text: &str) -> io::Result<()> {
        let memory = GlobalText::from_units(&to_clipboard_units(text))?;
        let clipboard = OpenedClipboard::open()?;
        clipboard.empty()?;
        memory.hand_to_clipboard()
    }

    pub(super) fn read_text() -> io::Result<String> {
        let _clipboard = OpenedClipboard::open()?;
        if unsafe { IsClipboardFormatAvailable(unicode_text_format()) } == 0 {
            return Ok(String::new());
        }
        let handle = unsafe { GetClipboardData(unicode_text_format()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let byte_len = unsafe { GlobalSize(handle) };
        let data = unsafe { GlobalLock(handle) } as *const u16;
        if data.is_null() {
            return Err(io::Error::last_os_error());
        }
        let units =
            unsafe { std::slice::from_raw_parts(data, byte_len / std::mem::size_of::<u16>()) }
                .to_vec();
        unsafe {
            GlobalUnlock(handle);
        }
        Ok(from_clipboard_units(&units))
    }

    pub(super) fn clear() -> io::Result<()> {
        let clipboard = OpenedClipboard::open()?;
        clipboard.empty()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use std::io;

    fn unsupported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "no host clipboard on this host")
    }

    pub(super) fn write_text(_text: &str) -> io::Result<()> {
        Err(unsupported())
    }

    pub(super) fn read_text() -> io::Result<String> {
        Err(unsupported())
    }

    pub(super) fn clear() -> io::Result<()> {
        Err(unsupported())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_parses_only_one_and_zero() {
        assert_eq!(parse_setting(None), HostClipboardSetting::Default);
        assert_eq!(parse_setting(Some("1")), HostClipboardSetting::On);
        assert_eq!(parse_setting(Some("0")), HostClipboardSetting::Off);
        assert_eq!(parse_setting(Some("true")), HostClipboardSetting::Invalid);
        assert_eq!(parse_setting(Some("")), HostClipboardSetting::Invalid);
    }

    #[test]
    fn default_setting_keeps_host_clipboard_off_in_headless_and_automated_runs() {
        assert!(resolve_enabled(HostClipboardSetting::Default, false, false));
        assert!(!resolve_enabled(HostClipboardSetting::Default, true, false));
        assert!(!resolve_enabled(HostClipboardSetting::Default, false, true));
        assert!(!resolve_enabled(HostClipboardSetting::Invalid, true, true));
    }

    #[test]
    fn explicit_setting_overrides_headless_and_automation() {
        assert!(resolve_enabled(HostClipboardSetting::On, true, true));
        assert!(!resolve_enabled(HostClipboardSetting::Off, false, false));
    }

    #[test]
    fn host_clipboard_is_never_touched_by_unit_tests() {
        assert!(!enabled());
        assert_eq!(read_text(), None);
    }

    #[cfg(windows)]
    mod windows_text {
        use super::super::platform::{from_clipboard_units, to_clipboard_units};

        fn units(text: &str) -> Vec<u16> {
            text.encode_utf16().collect()
        }

        #[test]
        fn outgoing_text_is_nul_terminated_utf16() {
            let mut expected = units("abc");
            expected.push(0);
            assert_eq!(to_clipboard_units("abc"), expected);
        }

        #[test]
        fn outgoing_line_feeds_become_crlf_once() {
            let mut expected = units("a\r\nb\r\nc");
            expected.push(0);
            assert_eq!(to_clipboard_units("a\nb\r\nc"), expected);
        }

        #[test]
        fn non_ascii_and_astral_text_round_trips() {
            let text = "blåbær 7×8 = 56 \u{1F600} \u{4E2D}\u{6587}";
            assert_eq!(from_clipboard_units(&to_clipboard_units(text)), text);
        }

        #[test]
        fn multi_line_text_round_trips_with_line_feeds() {
            let text = "first\nsecond\n\nfourth";
            assert_eq!(from_clipboard_units(&to_clipboard_units(text)), text);
        }

        #[test]
        fn incoming_text_stops_at_first_nul() {
            let mut raw = units("kept");
            raw.push(0);
            raw.extend(units("garbage"));
            assert_eq!(from_clipboard_units(&raw), "kept");
        }

        #[test]
        fn incoming_text_without_terminator_is_read_to_the_end() {
            assert_eq!(from_clipboard_units(&units("whole")), "whole");
        }

        #[test]
        fn incoming_crlf_becomes_line_feed_and_lone_cr_is_kept() {
            assert_eq!(from_clipboard_units(&units("a\r\nb\rc")), "a\nb\rc");
        }

        #[test]
        fn incoming_lone_surrogate_becomes_replacement_character() {
            let raw = vec![u16::from(b'x'), 0xD800, u16::from(b'y'), 0];
            assert_eq!(from_clipboard_units(&raw), "x\u{FFFD}y");
        }

        #[test]
        #[ignore = "replaces the text on the real Windows clipboard"]
        fn real_windows_clipboard_round_trip() {
            let text = "Aesop Fenestra W4 clipboard test: blåbær \u{1F600}\nline two";
            super::super::platform::write_text(text).expect("write clipboard");
            assert_eq!(
                super::super::platform::read_text().expect("read clipboard"),
                text
            );
            super::super::platform::clear().expect("clear clipboard");
            assert_eq!(
                super::super::platform::read_text().expect("read cleared clipboard"),
                ""
            );
        }
    }
}
