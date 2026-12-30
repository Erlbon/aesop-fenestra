use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::app_icon;
use crate::config::DisplaySize;
use crate::dex_run;
use crate::error::{FenestraError, Result};
use crate::fdroid;
use crate::framework::android::app::service::ServiceBindOutcome;
use crate::host_window::DockedPlace;
use crate::inspect;
use crate::install;
use crate::launch;
use crate::package_info;
use crate::prefix::FenestraPrefix;
use crate::trace;

const FEATURES: &[&str] = &[
    "prefix",
    "list-json",
    "inspect-json",
    "icon",
    "keep-data",
    "size",
    "app-identity",
    "signer-check",
    "clear-data",
    "clear-cache",
    "fullscreen",
    "error-file",
    "fdroid",
    "docked",
    "dream",
];

#[derive(Debug, Default)]
struct GlobalOptions {
    verbose: bool,
    trace_categories: Option<String>,
    prefix: Option<OsString>,
}

impl GlobalOptions {
    fn trace_config(&self) -> trace::TraceConfig {
        trace::TraceConfig::from_options(self.verbose, self.trace_categories.as_deref())
    }
}

pub fn run() -> Result<()> {
    let mut args = env::args_os();
    let program = args
        .next()
        .unwrap_or_else(|| OsString::from("aesopfenestra"));
    let (options, args) = parse_global_options(&program, args.collect())?;
    trace::configure(options.trace_config());
    if let Some(prefix) = &options.prefix {
        env::set_var("AESOP_FENESTRA_PREFIX", prefix);
    }

    let mut args = args.into_iter();
    let Some(command) = args.next() else {
        return Err(FenestraError::new(usage(&program)));
    };

    if command == OsStr::new("version") {
        return run_version(&program, args.collect());
    }

    if command == OsStr::new("inspect") {
        return run_inspect(&program, args.collect());
    }

    if command == OsStr::new("dex-run") {
        return run_dex_run(&program, args.collect());
    }

    if command == OsStr::new("install") {
        return run_install(&program, args.collect());
    }

    if command == OsStr::new("list") {
        return run_list(&program, args.collect());
    }

    if command == OsStr::new("uninstall") {
        return run_uninstall(&program, args.collect());
    }

    if command == OsStr::new("launch") {
        return run_launch_installed(&program, args.collect());
    }

    if command == OsStr::new("bind-service") {
        return run_bind_service(&program, args.collect());
    }

    if command == OsStr::new("icon") {
        return run_icon(&program, args.collect());
    }

    if command == OsStr::new("clear-data") {
        return run_clear_data(&program, args.collect());
    }

    if command == OsStr::new("clear-cache") {
        return run_clear_cache(&program, args.collect());
    }

    if command == OsStr::new("fdroid") {
        return fdroid::run(args.collect());
    }

    run_launch(&program, command, args.collect())
}

fn parse_global_options(
    program: &OsStr,
    args: Vec<OsString>,
) -> Result<(GlobalOptions, Vec<OsString>)> {
    let mut options = GlobalOptions::default();
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];

        if arg == OsStr::new("--") {
            return Ok((options, args[index + 1..].to_vec()));
        }

        if arg == OsStr::new("--verbose") || arg == OsStr::new("-v") {
            options.verbose = true;
            index += 1;
            continue;
        }

        if arg == OsStr::new("--trace") {
            index += 1;
            let Some(value) = args.get(index) else {
                return Err(FenestraError::new(format!(
                    "--trace expects a comma-separated category list\n\n{}",
                    usage(program)
                )));
            };
            options.trace_categories = Some(trace_argument_value(value)?);
            index += 1;
            continue;
        }

        if let Some(value) = trace_equals_value(arg)? {
            options.trace_categories = Some(value);
            index += 1;
            continue;
        }

        if arg == OsStr::new("--prefix") {
            index += 1;
            let Some(value) = args.get(index) else {
                return Err(FenestraError::new(format!(
                    "--prefix expects a directory\n\n{}",
                    usage(program)
                )));
            };
            options.prefix = Some(prefix_value(value)?);
            index += 1;
            continue;
        }

        if let Some(value) = prefix_equals_value(arg) {
            options.prefix = Some(prefix_value(&value)?);
            index += 1;
            continue;
        }

        return Ok((options, args[index..].to_vec()));
    }

    Ok((options, Vec::new()))
}

fn trace_equals_value(arg: &OsStr) -> Result<Option<String>> {
    let Some(value) = arg.to_str() else {
        return Ok(None);
    };

    let Some(value) = value.strip_prefix("--trace=") else {
        return Ok(None);
    };

    Ok(Some(value.to_owned()))
}

fn prefix_equals_value(arg: &OsStr) -> Option<OsString> {
    arg.to_str()
        .and_then(|value| value.strip_prefix("--prefix="))
        .map(OsString::from)
}

fn prefix_value(value: &OsStr) -> Result<OsString> {
    if value.is_empty() {
        return Err(FenestraError::new("--prefix is empty"));
    }

    Ok(value.to_owned())
}

fn run_version(program: &OsStr, args: Vec<OsString>) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");

    if args.is_empty() {
        println!("aesopfenestra {version}");
        return Ok(());
    }

    if args.len() == 1 && args[0] == OsStr::new("--json") {
        println!(
            "{}",
            serde_json::json!({ "version": version, "features": FEATURES })
        );
        return Ok(());
    }

    Err(FenestraError::new(format!(
        "version expects no arguments or --json\n\n{}",
        usage(program)
    )))
}

fn trace_argument_value(value: &OsStr) -> Result<String> {
    let Some(value) = value.to_str() else {
        return Err(FenestraError::new("--trace value is not valid UTF-8"));
    };

    Ok(value.to_owned())
}

pub(crate) fn take_flag(args: &mut Vec<OsString>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|arg| arg != OsStr::new(flag));

    args.len() != before
}

pub(crate) fn take_option(args: &mut Vec<OsString>, name: &str) -> Result<Option<String>> {
    let Some(position) = args.iter().position(|arg| arg == OsStr::new(name)) else {
        return Ok(None);
    };
    if position + 1 >= args.len() {
        return Err(FenestraError::new(format!("{name} expects a value")));
    }
    let value = args.remove(position + 1);
    args.remove(position);

    value
        .into_string()
        .map(Some)
        .map_err(|_| FenestraError::new(format!("{name} value is not valid UTF-8")))
}

fn run_inspect(program: &OsStr, mut args: Vec<OsString>) -> Result<()> {
    let json = take_flag(&mut args, "--json");
    if args.len() != 1 {
        return Err(FenestraError::new(format!(
            "inspect expects exactly one APK path\n\n{}",
            usage(program)
        )));
    }

    let apk_path = PathBuf::from(&args[0]);
    if json {
        println!("{}", package_info::inspect_json(&apk_path)?);
        return Ok(());
    }
    let report = inspect::inspect_apk(&apk_path)?;
    println!("{report}");

    Ok(())
}

fn run_dex_run(program: &OsStr, args: Vec<OsString>) -> Result<()> {
    if args.len() != 3 {
        return Err(FenestraError::new(format!(
            "dex-run expects an APK path, class name, and method name\n\n{}",
            usage(program)
        )));
    }

    let apk_path = PathBuf::from(&args[0]);
    let Some(class_name) = args[1].to_str() else {
        return Err(FenestraError::new("dex-run class name is not valid UTF-8"));
    };
    let Some(method_name) = args[2].to_str() else {
        return Err(FenestraError::new("dex-run method name is not valid UTF-8"));
    };

    dex_run::run_dex_method(&apk_path, class_name, method_name)
}

fn run_install(program: &OsStr, args: Vec<OsString>) -> Result<()> {
    if args.len() != 1 {
        return Err(FenestraError::new(format!(
            "install expects exactly one APK path\n\n{}",
            usage(program)
        )));
    }

    launch::install(&PathBuf::from(&args[0]))
}

fn run_list(program: &OsStr, mut args: Vec<OsString>) -> Result<()> {
    let json = take_flag(&mut args, "--json");
    if !args.is_empty() {
        return Err(FenestraError::new(format!(
            "list expects no arguments besides --json\n\n{}",
            usage(program)
        )));
    }

    let prefix = FenestraPrefix::default()?;
    if json {
        println!("{}", package_info::installed_json(&prefix)?);
        return Ok(());
    }
    let installed = install::list_installed(&prefix)?;

    if installed.is_empty() {
        println!("no packages installed");
        return Ok(());
    }

    for artifact in &installed {
        println!("{}", artifact.package_name);
        println!("  launch activity: {}", artifact.launch_activity);
        println!("  source: {}", artifact.source_apk.display());
        println!("  size: {} bytes", artifact.source_size);
    }

    Ok(())
}

fn print_host_transact(
    code: i32,
    reply: Option<crate::framework::android::os::binder_proxy::HostTransactReply>,
) {
    let Some(reply) = reply else {
        println!("transact {code}: not run (missing primitive or no binder, see summary)");
        return;
    };
    println!(
        "transact {code}: handled={} reply bytes={}",
        reply.handled, reply.reply_size
    );
    if let Some((exception_code, message)) = reply.exception {
        println!(
            "transact {code}: exception code {exception_code}: {}",
            message.as_deref().unwrap_or("no message")
        );
    }
}

fn run_bind_service(program: &OsStr, mut args: Vec<OsString>) -> Result<()> {
    let transact_code = take_option(&mut args, "--transact")?
        .map(|code| {
            code.parse::<i32>()
                .map_err(|_| FenestraError::new(format!("--transact `{code}` is not an integer")))
        })
        .transpose()?;
    let parcel_script = take_option(&mut args, "--parcel")?;
    let client_package = take_option(&mut args, "--as")?;
    let then = take_option(&mut args, "--then")?
        .map(|value| {
            let (code, script) = value
                .split_once(':')
                .ok_or_else(|| FenestraError::new("--then expects <code>:<parcel script>"))?;
            let code = code.parse::<i32>().map_err(|_| {
                FenestraError::new(format!("--then code `{code}` is not an integer"))
            })?;
            Ok::<_, FenestraError>((code, script.to_owned()))
        })
        .transpose()?;
    let [action] = args.as_slice() else {
        return Err(FenestraError::new(format!(
            "bind-service expects exactly one intent action\n\n{}",
            usage(program)
        )));
    };
    let Some(action) = action.to_str() else {
        return Err(FenestraError::new("bind-service action is not valid UTF-8"));
    };
    let prefix = FenestraPrefix::default()?;
    let transact = transact_code.map(|code| dex_run::HostTransact {
        then: then.as_ref().map(|(code, script)| (*code, script.as_str())),
        code,
        parcel_script: parcel_script.as_deref(),
        client_package: client_package.as_deref(),
    });
    let Some(report) = dex_run::bind_service_by_action(&prefix, action, transact.as_ref())? else {
        return Err(FenestraError::new(format!(
            "no installed package has a service with action {action}"
        )));
    };
    println!("service: {}/{}", report.package, report.service);
    match report.outcome {
        ServiceBindOutcome::NoSuchService => println!("result: service class not found"),
        ServiceBindOutcome::Thrown(class) => println!("result: onCreate/onBind threw {class}"),
        ServiceBindOutcome::NoBinder => println!("result: onBind returned no binder"),
        ServiceBindOutcome::Bound {
            binder_class,
            interface_descriptor,
            ..
        } => {
            println!("result: bound");
            println!(
                "binder class: {}",
                binder_class.as_deref().unwrap_or("unknown")
            );
            println!(
                "interface descriptor: {}",
                interface_descriptor.as_deref().unwrap_or("none")
            );
        }
    }
    if let Some(code) = transact_code {
        print_host_transact(code, report.transact);
    }
    for (code, parcel) in &report.callbacks {
        let words: Vec<String> = parcel
            .as_bytes()
            .chunks(4)
            .map(|word| {
                word.iter()
                    .rev()
                    .map(|byte| format!("{byte:02x}"))
                    .collect()
            })
            .collect();
        println!(
            "callback to host binder: code {code}, {} bytes: {}",
            parcel.size(),
            words.join(" ")
        );
    }
    if let Some((code, _)) = then {
        print_host_transact(code, report.then);
    }
    Ok(())
}

fn run_uninstall(program: &OsStr, mut args: Vec<OsString>) -> Result<()> {
    let keep_data = take_flag(&mut args, "--keep-data");
    let package_name = single_package_argument(program, "uninstall", &args)?;
    let prefix = FenestraPrefix::default()?;
    if keep_data {
        install::uninstall_keeping_data(&prefix, package_name)?;
        println!("uninstalled {package_name}, its data was kept");
    } else {
        install::uninstall(&prefix, package_name)?;
        println!("uninstalled {package_name}");
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    crate::app_box::forget(&prefix, package_name)?;

    Ok(())
}

fn run_clear_data(program: &OsStr, args: Vec<OsString>) -> Result<()> {
    let package_name = single_package_argument(program, "clear-data", &args)?;
    install::clear_data(&FenestraPrefix::default()?, package_name)?;
    println!("cleared the data of {package_name}");

    Ok(())
}

fn run_clear_cache(program: &OsStr, args: Vec<OsString>) -> Result<()> {
    let package_name = single_package_argument(program, "clear-cache", &args)?;
    install::clear_cache(&FenestraPrefix::default()?, package_name)?;
    println!("cleared the cache of {package_name}");

    Ok(())
}

fn run_launch_installed(program: &OsStr, mut args: Vec<OsString>) -> Result<()> {
    let size_word = take_option(&mut args, "--size")?;
    let fullscreen_flag = take_flag(&mut args, "--fullscreen");
    let dream = take_flag(&mut args, "--dream");
    let docked = take_option(&mut args, "--docked")?
        .map(|place| DockedPlace::parse(&place))
        .transpose()?;
    let fullscreen_flag = fullscreen_flag || (dream && docked.is_none());
    let (size, fullscreen) = parse_launch_window(size_word.as_deref(), fullscreen_flag)?;
    let error_file = take_option(&mut args, "--error-file")?;
    let package_name = single_package_argument(program, "launch", &args)?;
    let result =
        launch::launch_installed_with_window(package_name, size, fullscreen, docked, dream);
    if let (Err(error), Some(path)) = (&result, error_file) {
        std::fs::write(&path, error.to_string()).map_err(|write_error| {
            FenestraError::with_source(format!("failed to write `{path}`"), write_error)
        })?;
    }
    result
}

/// Turns `--size <word>` and `--fullscreen` into a display size and a
/// start-full-screen choice. `--size fullscreen` and a bare `--fullscreen`
/// both mean the landscape TV display shown full screen; `--fullscreen` next
/// to a named size keeps that size and only starts full screen.
fn parse_launch_window(
    size_word: Option<&str>,
    fullscreen_flag: bool,
) -> Result<(Option<DisplaySize>, bool)> {
    match (size_word, fullscreen_flag) {
        (Some("fullscreen"), _) | (None, true) => Ok((Some(DisplaySize::landscape_tv()), true)),
        (Some(word), fullscreen) => Ok((Some(DisplaySize::preset(word)?), fullscreen)),
        (None, false) => Ok((None, false)),
    }
}

fn run_icon(program: &OsStr, mut args: Vec<OsString>) -> Result<()> {
    let pixels = match take_option(&mut args, "--size")? {
        Some(value) => value
            .parse::<u32>()
            .map_err(|_| FenestraError::new(format!("--size `{value}` is not a number")))?,
        None => app_icon::DEFAULT_ICON_PIXELS,
    };
    if args.len() != 2 {
        return Err(FenestraError::new(format!(
            "icon expects a package name and an output PNG path\n\n{}",
            usage(program)
        )));
    }
    let package_name = args[0]
        .to_str()
        .ok_or_else(|| FenestraError::new("icon package name is not valid UTF-8"))?;
    let prefix = FenestraPrefix::default()?;
    let installed = install::InstalledApp::load(&prefix, package_name)?;
    let icon = app_icon::render_launcher_icon(&installed.source_apk, pixels)?;
    std::fs::write(&args[1], icon.encode_png()?).map_err(|error| {
        FenestraError::with_source(
            format!("failed to write `{}`", PathBuf::from(&args[1]).display()),
            error,
        )
    })?;

    Ok(())
}

fn single_package_argument<'a>(
    program: &OsStr,
    command: &str,
    args: &'a [OsString],
) -> Result<&'a str> {
    if args.len() != 1 {
        return Err(FenestraError::new(format!(
            "{command} expects exactly one package name\n\n{}",
            usage(program)
        )));
    }

    args[0]
        .to_str()
        .ok_or_else(|| FenestraError::new(format!("{command} package name is not valid UTF-8")))
}

fn run_launch(program: &OsStr, apk_path: OsString, args: Vec<OsString>) -> Result<()> {
    if !args.is_empty() {
        return Err(FenestraError::new(format!(
            "launch expects exactly one APK path\n\n{}",
            usage(program)
        )));
    }

    launch::launch_apk(&PathBuf::from(apk_path))
}

fn usage(program: &OsStr) -> String {
    let program_name = Path::new(program)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("aesopfenestra");

    let options = "[--prefix dir] [--verbose] [--trace categories]";
    let commands = [
        "inspect [--json] <apk>",
        "dex-run <apk> <class> <method>",
        "install <apk>",
        "list [--json]",
        "launch [--size phone|large|tablet|fullscreen] [--fullscreen] [--docked x,y,width,height] [--dream] [--error-file path] <package>",
        "bind-service [--transact code [--parcel script] [--as package] [--then code:script]] <intent-action>",
        "uninstall [--keep-data] <package>",
        "icon <package> <out.png> [--size pixels]",
        "clear-data <package>",
        "clear-cache <package>",
        fdroid::USAGE,
        "version [--json]",
        "<apk>",
    ];
    let lines: Vec<String> = commands
        .iter()
        .map(|command| format!("{program_name} {options} {command}"))
        .collect();

    format!("usage: {}", lines.join("\n       "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn prefix_before_the_command_is_taken_and_removed() {
        let (options, rest) = parse_global_options(
            OsStr::new("aesopfenestra"),
            os(&["--prefix", "C:\\Roda\\Android", "launch", "org.example.app"]),
        )
        .unwrap();

        assert_eq!(options.prefix, Some(OsString::from("C:\\Roda\\Android")));
        assert_eq!(rest, os(&["launch", "org.example.app"]));
    }

    #[test]
    fn prefix_equals_form_is_taken() {
        let (options, rest) = parse_global_options(
            OsStr::new("aesopfenestra"),
            os(&["--prefix=D:\\apps", "list"]),
        )
        .unwrap();

        assert_eq!(options.prefix, Some(OsString::from("D:\\apps")));
        assert_eq!(rest, os(&["list"]));
    }

    #[test]
    fn prefix_mixes_with_other_global_options() {
        let (options, rest) = parse_global_options(
            OsStr::new("aesopfenestra"),
            os(&[
                "-v", "--prefix", "p", "--trace", "launch", "version", "--json",
            ]),
        )
        .unwrap();

        assert!(options.verbose);
        assert_eq!(options.prefix, Some(OsString::from("p")));
        assert_eq!(options.trace_categories.as_deref(), Some("launch"));
        assert_eq!(rest, os(&["version", "--json"]));
    }

    #[test]
    fn prefix_without_a_value_or_empty_is_refused() {
        assert!(parse_global_options(OsStr::new("aesopfenestra"), os(&["--prefix"])).is_err());
        assert!(parse_global_options(OsStr::new("aesopfenestra"), os(&["--prefix", ""])).is_err());
        assert!(parse_global_options(OsStr::new("aesopfenestra"), os(&["--prefix="])).is_err());
    }

    // Truth origin: Erlend's decision of 11 Dec 2026 (REPORT.md 7b): `launch
    // --size fullscreen` or `--fullscreen` gives the landscape TV display
    // (960x540 dp, a 1920x1080 panel at 2x) shown full screen; the named sizes
    // keep their own display.
    #[test]
    fn fullscreen_words_give_the_landscape_tv_display_full_screen() {
        let tv = DisplaySize::new(960, 540).unwrap();

        assert_eq!(
            parse_launch_window(Some("fullscreen"), false).unwrap(),
            (Some(tv), true)
        );
        assert_eq!(parse_launch_window(None, true).unwrap(), (Some(tv), true));
        assert_eq!(
            parse_launch_window(Some("fullscreen"), true).unwrap(),
            (Some(tv), true)
        );
    }

    #[test]
    fn fullscreen_flag_next_to_a_named_size_keeps_that_size() {
        assert_eq!(
            parse_launch_window(Some("tablet"), true).unwrap(),
            (Some(DisplaySize::new(800, 1280).unwrap()), true)
        );
        assert_eq!(
            parse_launch_window(Some("phone"), false).unwrap(),
            (Some(DisplaySize::new(420, 760).unwrap()), false)
        );
        assert_eq!(parse_launch_window(None, false).unwrap(), (None, false));
        assert!(parse_launch_window(Some("huge"), false).is_err());
    }

    #[test]
    fn version_lists_the_fullscreen_feature() {
        assert!(FEATURES.contains(&"fullscreen"));
    }

    #[test]
    fn a_failed_launch_writes_its_error_to_the_error_file() {
        let file = std::env::temp_dir().join(format!("fenestra-error-{}.txt", std::process::id()));
        let args = os(&["--error-file", file.to_str().unwrap(), "no.such.app"]);

        let error = run_launch_installed(OsStr::new("aesopfenestra"), args).unwrap_err();

        let written = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(written, error.to_string());
        assert!(written.contains("no.such.app"));
    }

    #[test]
    fn version_accepts_nothing_or_json_only() {
        let program = OsStr::new("aesopfenestra");

        assert!(run_version(program, Vec::new()).is_ok());
        assert!(run_version(program, os(&["--json"])).is_ok());
        assert!(run_version(program, os(&["--yaml"])).is_err());
        assert!(run_version(program, os(&["--json", "x"])).is_err());
    }
}
