#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let result = aesopfenestra::run_cli();
    aesopfenestra::report_missing_primitives();

    if let Err(error) = result {
        if !std::env::args().any(|argument| argument == "--error-file") {
            report(&error.to_string());
        }
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn report(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = "Aesop Fenestra"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn report(message: &str) {
    eprintln!("error: {message}");
}
