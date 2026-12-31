#[cfg(all(target_family = "wasm", feature = "jit"))]
compile_error!(
    "the `jit` feature is unavailable on WebAssembly; build with `--no-default-features`"
);

mod abi;
#[cfg(not(target_os = "emscripten"))]
mod activity_runtime;
#[cfg(target_os = "emscripten")]
#[path = "activity_runtime_emscripten.rs"]
mod activity_runtime;
mod android_framework;
mod apk;
mod apk_signature;
#[cfg(all(windows, target_arch = "x86_64"))]
mod app_box;
mod app_icon;
mod app_identity;
mod audio;
mod automation;
mod binary_xml;
#[cfg(unix)]
mod capability_fs;
#[cfg(windows)]
#[path = "capability_fs_windows.rs"]
mod capability_fs;
#[cfg(all(unix, not(target_os = "emscripten")))]
mod capability_sqlite;
#[cfg(windows)]
#[path = "capability_sqlite_windows.rs"]
mod capability_sqlite;
mod cli;
mod collection_check;
mod config;
mod dex;
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
mod dex3oat;
mod dex_interpreter;
mod dex_run;
mod elf;
mod error;
mod external_storage;
mod fdroid;
mod font_fallback;
mod frame_clock;
mod framework;
mod fxhash;
mod gles2;
mod guest_filesystem;
mod host_bridge;
mod host_clipboard;
mod host_network;
mod host_window;
mod icu;
mod input;
mod input_dispatcher;
mod inspect;
mod install;
mod jar_signature;
mod java_library;
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
mod jit;
mod launch;
mod layout_render;
mod manifest;
mod media;
mod method_metrics;
mod missing;
mod native_deps;
mod native_library;
mod native_runtime;
mod package_info;
mod parcel_script;
mod permissions;
mod prefix;
mod render_metrics;
mod resource_table;
mod skia_renderer;
mod theme;
mod trace;
mod ui;
mod utf16_text;
mod vm_abi;
mod window_manager;

pub use error::{FenestraError, Result};

pub fn run_cli() -> Result<()> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        app_box::open_channel();
        let result = cli::run();
        if result.as_ref().is_err_and(app_box::report_error) {
            std::process::exit(1);
        }
        result
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    cli::run()
}

pub fn report_missing_primitives() {
    missing::report();
}

#[cfg(target_os = "emscripten")]
pub fn launch_web_apk(path: &std::path::Path, width: u32, height: u32) -> Result<()> {
    let display_size = config::DisplaySize::new(width, height)?;
    launch::launch_apk_with_display_size(path, Some(display_size))
}
