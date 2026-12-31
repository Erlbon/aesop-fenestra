use std::ffi::{c_void, OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, RawHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::{
    CloseHandle, LocalFree, SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSidToSidW, GetNamedSecurityInfoW, SetEntriesInAclW, SetNamedSecurityInfoW,
    EXPLICIT_ACCESS_W, GRANT_ACCESS, SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN,
};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows_sys::Win32::Security::{
    EqualSid, FreeSid, GetAce, GetTokenInformation, TokenIsAppContainer, ACCESS_ALLOWED_ACE, ACL,
    DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_CAPABILITIES,
    SID_AND_ATTRIBUTES, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
};
use windows_sys::Win32::System::Console::{
    GetConsoleWindow, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::SystemServices::{ACCESS_ALLOWED_ACE_TYPE, SE_GROUP_ENABLED};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetCurrentProcess, GetExitCodeProcess,
    InitializeProcThreadAttributeList, OpenProcessToken, ResumeThread, TerminateProcess,
    UpdateProcThreadAttribute, WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED,
    EXTENDED_STARTUPINFO_PRESENT, INFINITE, PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, STARTF_USESTDHANDLES, STARTUPINFOEXW,
};

use crate::config::{DisplaySize, FenestraConfig};
use crate::dex_run::DexHostAction;
use crate::error::{FenestraError, Result};
use crate::external_storage;
use crate::host_window::DockedPlace;
use crate::install::{self, InstalledApp};
use crate::prefix::FenestraPrefix;

const PIPE_VARIABLE: &str = "AESOP_FENESTRA_BOX_PIPE";
const DISPLAY_VARIABLE: &str = "AESOP_FENESTRA_BOX_DISPLAY";
const NATIVE_ABI: &str = "x86_64";
const NETWORK_CAPABILITIES: [&str; 2] = ["S-1-15-3-1", "S-1-15-3-3"];
const READ: u32 = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;
const MODIFY: u32 = READ | FILE_GENERIC_WRITE | DELETE;
const ONLY_THIS: u32 = 0;
const AND_EVERYTHING_BELOW: u32 = 3;

pub(crate) fn inside() -> bool {
    static INSIDE: OnceLock<bool> = OnceLock::new();
    *INSIDE.get_or_init(|| {
        let mut token: HANDLE = null_mut();
        let mut boxed = 0u32;
        let mut length = 0;
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let read = GetTokenInformation(
                token,
                TokenIsAppContainer,
                (&mut boxed as *mut u32).cast(),
                size_of::<u32>() as u32,
                &mut length,
            );
            CloseHandle(token);
            read != 0 && boxed != 0
        }
    })
}

pub(crate) fn needed(app: &InstalledApp) -> bool {
    !inside()
        && app
            .native_libraries
            .iter()
            .any(|library| library.abi == NATIVE_ABI)
}

pub(crate) fn run(
    prefix: &FenestraPrefix,
    app: &InstalledApp,
    display: DisplaySize,
    fullscreen: bool,
    docked: Option<DockedPlace>,
    dream: bool,
) -> Result<()> {
    let root = std::path::absolute(prefix.root()).map_err(failed("find the prefix"))?;
    let sid = Sid::of_container(&container_name(&root, &app.package_name))?;
    hand_over(prefix, &root, app, &sid)?;
    let manifest = crate::inspect::inspect_apk(&app.source_apk)?;
    let network = manifest
        .manifest()
        .permissions
        .iter()
        .any(|permission| permission.name == "android.permission.INTERNET");
    let capabilities = if network {
        NETWORK_CAPABILITIES
            .iter()
            .map(|text| Sid::parse(text))
            .collect::<Result<Vec<_>>>()?
    } else {
        Vec::new()
    };

    let mut arguments: Vec<OsString> =
        vec!["--prefix".into(), root.clone().into(), "launch".into()];
    if fullscreen {
        arguments.push("--fullscreen".into());
    }
    if dream {
        arguments.push("--dream".into());
    }
    if let Some(place) = docked {
        arguments.push("--docked".into());
        arguments.push(format!("{},{},{},{}", place.x, place.y, place.width, place.height).into());
    }
    arguments.push(app.package_name.clone().into());

    let program = std::env::current_exe().map_err(failed("find aesopfenestra"))?;
    std::env::set_var(
        DISPLAY_VARIABLE,
        format!("{}x{}", display.width(), display.height()),
    );
    let mut said = None;
    let code = spawn(
        &sid,
        &capabilities,
        &program,
        &arguments,
        &app.data_dir,
        |message| relay(prefix, &message, &mut said),
    );
    std::env::remove_var(DISPLAY_VARIABLE);
    match (code?, said) {
        (0, _) => Ok(()),
        (_, Some(error)) => Err(FenestraError::new(error)),
        (code, None) => Err(FenestraError::new(format!(
            "the app stopped inside its box (exit code {code:#x})\npackage: {}",
            app.package_name
        ))),
    }
}

pub(crate) fn displayed(config: FenestraConfig) -> Result<FenestraConfig> {
    let Some(size) = std::env::var(DISPLAY_VARIABLE).ok().filter(|_| inside()) else {
        return Ok(config);
    };
    let (width, height) = size
        .split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or_else(|| FenestraError::new(format!("bad display size for the box: {size}")))?;
    Ok(config.override_display_size(DisplaySize::new(width, height)?))
}

pub(crate) fn forget(prefix: &FenestraPrefix, package_name: &str) -> Result<()> {
    let root = std::path::absolute(prefix.root()).map_err(failed("find the prefix"))?;
    let name = wide(container_name(&root, package_name));
    unsafe { DeleteAppContainerProfile(name.as_ptr()) };
    Ok(())
}

pub(crate) fn open_channel() {
    if inside() {
        channel();
    }
}

pub(crate) fn send(message: Value) -> bool {
    channel().is_some_and(|pipe| {
        let mut pipe = pipe.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(pipe, "{message}").is_ok()
    })
}

pub(crate) fn report_error(error: &FenestraError) -> bool {
    send(json!({ "error": error.to_string() }))
}

fn channel() -> Option<&'static Mutex<File>> {
    static CHANNEL: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    CHANNEL
        .get_or_init(|| {
            let handle: usize = std::env::var(PIPE_VARIABLE).ok()?.parse().ok()?;
            if !inside() {
                return None;
            }
            std::env::remove_var(PIPE_VARIABLE);
            unsafe { SetHandleInformation(handle as HANDLE, HANDLE_FLAG_INHERIT, 0) };
            Some(Mutex::new(unsafe {
                File::from_raw_handle(handle as RawHandle)
            }))
        })
        .as_ref()
}

fn relay(prefix: &FenestraPrefix, message: &Value, said: &mut Option<String>) {
    let text = |key: &str| message.get(key).and_then(Value::as_str);
    let action = if let Some(url) = text("url").filter(|url| is_web_address(url)) {
        DexHostAction::OpenBrowser {
            url: url.to_owned(),
        }
    } else if let Some(package) =
        text("app").filter(|package| InstalledApp::load(prefix, package).is_ok())
    {
        DexHostAction::LaunchPackage {
            package_name: package.to_owned(),
        }
    } else {
        *said = text("error").map(str::to_owned).or(said.take());
        return;
    };
    if let Err(error) = crate::host_bridge::run_host_actions(&[action]) {
        eprintln!("warning: {error}");
    }
}

fn is_web_address(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && !url.chars().any(char::is_control)
}

fn container_name(root: &Path, package_name: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(root.to_string_lossy().to_lowercase());
    digest.update([0]);
    digest.update(package_name);
    let hex: String = digest
        .finalize()
        .iter()
        .take(20)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("AesopFenestra.{hex}")
}

fn hand_over(prefix: &FenestraPrefix, root: &Path, app: &InstalledApp, sid: &Sid) -> Result<()> {
    external_storage::provision_shared_storage(prefix)?;
    external_storage::provision_app_external_storage(prefix, &app.package_name)?;
    let program = std::env::current_exe().map_err(failed("find aesopfenestra"))?;
    if let Err(error) = sid.grant(&program, READ, ONLY_THIS) {
        eprintln!("warning: {error}");
    }
    let apps = root.join("apps");
    sid.grant(root, READ, ONLY_THIS)?;
    sid.grant(&root.join("config.json"), READ, ONLY_THIS)?;
    sid.grant(&apps, READ, ONLY_THIS)?;
    for installed in install::list_installed(prefix)? {
        let artifact = apps.join(installed.package_name).join("package.artifact");
        sid.grant(&artifact, READ, ONLY_THIS)?;
    }

    let app_dir = apps.join(&app.package_name);
    sid.grant_tree(&app_dir, READ)?;
    for folder in ["data", "data_de", "oat"] {
        let folder = app_dir.join(folder);
        fs::create_dir_all(&folder).map_err(failed("make an app folder"))?;
        sid.grant_tree(&folder, MODIFY)?;
    }

    let storage = root.join("storage");
    let android = storage.join("Android");
    sid.grant(&storage, READ, ONLY_THIS)?;
    sid.grant(&android, READ, ONLY_THIS)?;
    for kind in ["data", "obb", "media"] {
        sid.grant(&android.join(kind), READ, ONLY_THIS)?;
        let own = android.join(kind).join(&app.package_name);
        sid.grant_tree(&own, MODIFY)?;
    }
    for folder in external_storage::PUBLIC_DIRECTORIES {
        sid.grant_tree(&storage.join(folder), MODIFY)?;
    }
    Ok(())
}

struct Sid {
    sid: PSID,
    from_container: bool,
}

impl Drop for Sid {
    fn drop(&mut self) {
        unsafe {
            if self.from_container {
                FreeSid(self.sid);
            } else {
                LocalFree(self.sid);
            }
        }
    }
}

impl Sid {
    fn of_container(name: &str) -> Result<Self> {
        let name = wide(name);
        let mut sid: PSID = null_mut();
        let created = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                null(),
                0,
                &mut sid,
            )
        };
        if created < 0 {
            let derived =
                unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid) };
            if derived < 0 {
                return Err(FenestraError::new(format!(
                    "Windows made no box for the app (error {created:#x})"
                )));
            }
        }
        Ok(Self {
            sid,
            from_container: true,
        })
    }

    fn parse(text: &str) -> Result<Self> {
        let mut sid: PSID = null_mut();
        if unsafe { ConvertStringSidToSidW(wide(text).as_ptr(), &mut sid) } == 0 {
            return Err(failed("name a box permission")(io::Error::last_os_error()));
        }
        Ok(Self {
            sid,
            from_container: false,
        })
    }

    fn grant(&self, path: &Path, rights: u32, reach: u32) -> Result<()> {
        let refused = |code: u32| {
            FenestraError::with_source(
                format!("could not hand `{}` to the app's box", path.display()),
                io::Error::from_raw_os_error(code as i32),
            )
        };
        let name = wide(path);
        let mut present: *mut ACL = null_mut();
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        let read = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut present,
                null_mut(),
                &mut descriptor,
            )
        };
        if read != 0 {
            return Err(refused(read));
        }
        let mut result = Ok(());
        if !self.already_granted(present, rights) {
            let mut entry: EXPLICIT_ACCESS_W = unsafe { std::mem::zeroed() };
            entry.grfAccessPermissions = rights;
            entry.grfAccessMode = GRANT_ACCESS;
            entry.grfInheritance = reach;
            entry.Trustee.TrusteeForm = TRUSTEE_IS_SID;
            entry.Trustee.TrusteeType = TRUSTEE_IS_UNKNOWN;
            entry.Trustee.ptstrName = self.sid.cast();
            let mut merged: *mut ACL = null_mut();
            let mut code = unsafe { SetEntriesInAclW(1, &entry, present, &mut merged) };
            if code == 0 {
                code = unsafe {
                    SetNamedSecurityInfoW(
                        name.as_ptr(),
                        SE_FILE_OBJECT,
                        DACL_SECURITY_INFORMATION,
                        null_mut(),
                        null_mut(),
                        merged,
                        null(),
                    )
                };
                unsafe { LocalFree(merged.cast()) };
            }
            if code != 0 {
                result = Err(refused(code));
            }
        }
        unsafe { LocalFree(descriptor) };
        result
    }

    fn grant_tree(&self, path: &Path, rights: u32) -> Result<()> {
        let unreadable = failed("read a folder for the app's box");
        if !fs::symlink_metadata(path).map_err(&unreadable)?.is_dir() {
            return self.grant(path, rights, ONLY_THIS);
        }
        self.grant(path, rights, AND_EVERYTHING_BELOW)?;
        for entry in fs::read_dir(path).map_err(&unreadable)? {
            let entry = entry.map_err(&unreadable)?;
            if !entry.file_type().map_err(&unreadable)?.is_symlink() {
                self.grant_tree(&entry.path(), rights)?;
            }
        }
        Ok(())
    }

    fn already_granted(&self, list: *const ACL, rights: u32) -> bool {
        if list.is_null() {
            return false;
        }
        (0..u32::from(unsafe { (*list).AceCount })).any(|index| {
            let mut entry: *mut c_void = null_mut();
            if unsafe { GetAce(list, index, &mut entry) } == 0 {
                return false;
            }
            let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
            unsafe {
                u32::from((*entry).Header.AceType) == ACCESS_ALLOWED_ACE_TYPE
                    && (*entry).Mask & rights == rights
                    && EqualSid((&raw mut (*entry).SidStart).cast(), self.sid) != 0
            }
        })
    }
}

fn spawn(
    sid: &Sid,
    capabilities: &[Sid],
    program: &Path,
    arguments: &[OsString],
    folder: &Path,
    mut hear: impl FnMut(Value),
) -> Result<u32> {
    let last = || failed("start the app in its box")(io::Error::last_os_error());
    let mut reading: HANDLE = null_mut();
    let mut writing: HANDLE = null_mut();
    if unsafe { CreatePipe(&mut reading, &mut writing, null(), 0) } == 0 {
        return Err(last());
    }
    let reading = unsafe { File::from_raw_handle(reading as RawHandle) };
    let writing = unsafe { File::from_raw_handle(writing as RawHandle) };

    let standard = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE]
        .map(|which| unsafe { GetStdHandle(which) });
    let pipe = std::os::windows::io::AsRawHandle::as_raw_handle(&writing) as HANDLE;
    let mut inherited = vec![pipe];
    for handle in standard {
        if !handle.is_null() && handle != INVALID_HANDLE_VALUE && !inherited.contains(&handle) {
            inherited.push(handle);
        }
    }
    for &handle in &inherited {
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    }

    let mut permissions: Vec<SID_AND_ATTRIBUTES> = capabilities
        .iter()
        .map(|capability| SID_AND_ATTRIBUTES {
            Sid: capability.sid,
            Attributes: SE_GROUP_ENABLED as u32,
        })
        .collect();
    let mut security = SECURITY_CAPABILITIES {
        AppContainerSid: sid.sid,
        Capabilities: if permissions.is_empty() {
            null_mut()
        } else {
            permissions.as_mut_ptr()
        },
        CapabilityCount: permissions.len() as u32,
        Reserved: 0,
    };
    let mut size = 0;
    unsafe { InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut size) };
    let mut list = vec![0usize; size.div_ceil(size_of::<usize>())];
    let attributes = list.as_mut_ptr().cast::<c_void>();
    if unsafe { InitializeProcThreadAttributeList(attributes, 2, 0, &mut size) } == 0 {
        return Err(last());
    }
    let set = |attribute: u32, value: *const c_void, size: usize| unsafe {
        UpdateProcThreadAttribute(
            attributes,
            0,
            attribute as usize,
            value,
            size,
            null_mut(),
            null(),
        ) != 0
    };
    if !set(
        PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
        (&raw mut security).cast(),
        size_of::<SECURITY_CAPABILITIES>(),
    ) || !set(
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
        inherited.as_ptr().cast(),
        inherited.len() * size_of::<HANDLE>(),
    ) {
        return Err(last());
    }

    let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    [
        startup.StartupInfo.hStdInput,
        startup.StartupInfo.hStdOutput,
        startup.StartupInfo.hStdError,
    ] = standard;
    startup.lpAttributeList = attributes;

    let mut line: Vec<u16> = Vec::new();
    quote(program.as_os_str(), &mut line);
    for argument in arguments {
        line.push(u16::from(b' '));
        quote(argument, &mut line);
    }
    line.push(0);
    let window = if unsafe { GetConsoleWindow() }.is_null() {
        CREATE_NO_WINDOW
    } else {
        0
    };
    std::env::set_var(PIPE_VARIABLE, (pipe as usize).to_string());
    let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let started = unsafe {
        CreateProcessW(
            wide(program).as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_SUSPENDED | window,
            null(),
            wide(std::path::absolute(folder).map_err(failed("find the app folder"))?).as_ptr(),
            &startup.StartupInfo,
            &mut process,
        )
    };
    let failure = (started == 0).then(last);
    std::env::remove_var(PIPE_VARIABLE);
    unsafe { DeleteProcThreadAttributeList(attributes) };
    drop(writing);
    if let Some(error) = failure {
        return Err(error);
    }

    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let job = unsafe { CreateJobObjectW(null(), null()) };
    let tied = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) != 0
            && AssignProcessToJobObject(job, process.hProcess) != 0
    };
    if tied {
        unsafe { ResumeThread(process.hThread) };
        for line in BufReader::new(reading).lines().map_while(io::Result::ok) {
            if let Ok(message) = serde_json::from_str(&line) {
                hear(message);
            }
        }
    } else {
        unsafe { TerminateProcess(process.hProcess, 1) };
    }
    let mut code = 1;
    unsafe {
        WaitForSingleObject(process.hProcess, INFINITE);
        GetExitCodeProcess(process.hProcess, &mut code);
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
        CloseHandle(job);
    }
    Ok(code)
}

fn quote(argument: &OsStr, line: &mut Vec<u16>) {
    const QUOTE: u16 = b'"' as u16;
    const SLASH: u16 = b'\\' as u16;
    line.push(QUOTE);
    let mut slashes = 0;
    for unit in argument.encode_wide() {
        if unit == QUOTE {
            line.extend(std::iter::repeat_n(SLASH, slashes + 1));
        }
        slashes = if unit == SLASH { slashes + 1 } else { 0 };
        line.push(unit);
    }
    line.extend(std::iter::repeat_n(SLASH, slashes));
    line.push(QUOTE);
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

fn failed(what: &'static str) -> impl Fn(io::Error) -> FenestraError {
    move |error| FenestraError::with_source(format!("failed to {what}"), error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT_VARIABLE: &str = "AESOP_FENESTRA_BOX_TEST";

    #[test]
    fn a_boxed_process_reaches_only_what_it_was_handed() {
        if let Some(root) = std::env::var_os(ROOT_VARIABLE) {
            let root = std::path::PathBuf::from(root);
            assert!(inside());
            assert_eq!(
                fs::read(root.join("outside/secret"))
                    .map_err(|error| error.kind())
                    .unwrap_err(),
                io::ErrorKind::PermissionDenied
            );
            assert!(fs::write(root.join("bin/planted"), "x").is_err());
            fs::write(root.join("handed/written"), "x").expect("handed folder");
            fs::read(root.join("handed/moved")).expect("file moved into a handed folder");
            assert!(fs::read(root.join("handed/link/secret")).is_err());
            assert!(send(
                json!({ "url": "file:///C:/Windows/System32/calc.exe" })
            ));
            return;
        }
        assert!(!inside());
        let root = std::env::temp_dir().join(format!("aesopfenestra-box-{}", std::process::id()));
        for folder in ["bin", "handed", "outside"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join("outside/secret"), "secret").unwrap();
        let program = root.join("bin/tests.exe");
        fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let name = container_name(&root, "box.test");
        let sid = Sid::of_container(&name).unwrap();
        sid.grant(&root.join("bin"), READ, AND_EVERYTHING_BELOW)
            .unwrap();
        sid.grant_tree(&root.join("handed"), MODIFY).unwrap();
        fs::write(root.join("outside/moved"), "x").unwrap();
        fs::rename(root.join("outside/moved"), root.join("handed/moved")).unwrap();
        let linked = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([root.join("handed").join("link"), root.join("outside")])
            .output()
            .unwrap();
        assert!(linked.status.success());
        sid.grant_tree(&root.join("handed"), MODIFY).unwrap();

        std::env::set_var(ROOT_VARIABLE, &root);
        let mut heard = Vec::new();
        let code = spawn(
            &sid,
            &[],
            &program,
            &[
                "a_boxed_process_reaches_only_what_it_was_handed".into(),
                "--nocapture".into(),
            ],
            &root.join("handed"),
            |message| heard.push(message),
        );
        std::env::remove_var(ROOT_VARIABLE);
        unsafe { DeleteAppContainerProfile(wide(&name).as_ptr()) };

        assert_eq!(code.unwrap(), 0);
        assert!(root.join("handed/written").is_file());
        let url = heard[0]["url"].as_str().expect("message from the box");
        assert!(!is_web_address(url));
        fs::remove_dir(root.join("handed/link")).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }
}
