use crate::error::{Result, WinedroidError};

pub const APP_USER_MODEL_ID_PREFIX: &str = "Roda.Android";

pub fn app_user_model_id(package_name: &str) -> String {
    format!("{APP_USER_MODEL_ID_PREFIX}.{package_name}")
}

#[cfg(windows)]
pub fn apply_app_user_model_id(package_name: &str) -> Result<()> {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    let wide: Vec<u16> = app_user_model_id(package_name)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let result = unsafe { SetCurrentProcessExplicitAppUserModelID(wide.as_ptr()) };
    if result < 0 {
        return Err(WinedroidError::new(format!(
            "failed to set the Windows app identity (HRESULT 0x{:08x})",
            result as u32
        )));
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn apply_app_user_model_id(_package_name: &str) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_roda_android_dot_package() {
        assert_eq!(
            app_user_model_id("org.fossify.calculator"),
            "Roda.Android.org.fossify.calculator"
        );
    }

    #[cfg(windows)]
    #[test]
    fn identity_set_on_this_process_reads_back() {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::GetCurrentProcessExplicitAppUserModelID;

        apply_app_user_model_id("org.example.test").unwrap();

        let mut raw: *mut u16 = std::ptr::null_mut();
        let result = unsafe { GetCurrentProcessExplicitAppUserModelID(&mut raw) };
        assert!(result >= 0);
        let mut length = 0;
        while unsafe { *raw.add(length) } != 0 {
            length += 1;
        }
        let text = String::from_utf16(unsafe { std::slice::from_raw_parts(raw, length) }).unwrap();
        unsafe { CoTaskMemFree(raw.cast()) };

        assert_eq!(text, "Roda.Android.org.example.test");
    }
}
