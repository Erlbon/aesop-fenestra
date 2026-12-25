use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn has_required_ffmpeg_files(prefix: &Path) -> bool {
    let include = prefix.join("include");
    let lib = prefix.join("lib");
    include.join("libavcodec/avcodec.h").is_file()
        && include.join("libavformat/avformat.h").is_file()
        && include.join("libswresample/swresample.h").is_file()
        && include.join("libavutil/avutil.h").is_file()
        && lib.join("libavformat.a").is_file()
        && lib.join("libavcodec.a").is_file()
        && lib.join("libswresample.a").is_file()
        && lib.join("libavutil.a").is_file()
}

fn resolve_ffmpeg_prefix(variant: &str) -> Option<PathBuf> {
    if let Some(dir) = env::var_os("AESOP_FENESTRA_FFMPEG_DIR") {
        let path = PathBuf::from(dir);
        if has_required_ffmpeg_files(&path) {
            return Some(path);
        }
        panic!(
            "AESOP_FENESTRA_FFMPEG_DIR={} is missing required FFmpeg headers or static archives (libavformat.a, libavcodec.a, libswresample.a, libavutil.a)",
            path.display()
        );
    }

    let cache_root = env::var_os("AESOP_FENESTRA_FFMPEG_CACHE_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/aesopfenestra-ffmpeg"))
        })
        .or_else(|| {
            env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".cache/aesopfenestra-ffmpeg"))
        })?;

    let pointer = cache_root.join(format!("current-{variant}"));
    println!("cargo:rerun-if-changed={}", pointer.display());
    if let Ok(contents) = fs::read_to_string(&pointer) {
        let candidate = PathBuf::from(contents.trim());
        if has_required_ffmpeg_files(&candidate) {
            return Some(candidate);
        }
    }

    let prefix_head = format!("ffmpeg-7.1.1-{variant}-");
    if let Ok(entries) = fs::read_dir(&cache_root) {
        let mut matches: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| name.starts_with(&prefix_head))
                    && has_required_ffmpeg_files(p)
            })
            .collect();
        matches.sort();
        if let Some(found) = matches.pop() {
            return Some(found);
        }
    }

    None
}

fn main() {
    println!("cargo:rerun-if-env-changed=AESOP_FENESTRA_FFMPEG_DIR");
    println!("cargo:rerun-if-env-changed=AESOP_FENESTRA_FFMPEG_CACHE_DIR");
    println!("cargo:rerun-if-changed=src/media/ffmpeg_shim.c");

    if env::var_os("CARGO_FEATURE_MEDIA_FFMPEG").is_none() {
        return;
    }
    if env::var("CARGO_CFG_TARGET_FAMILY").as_deref() == Ok("wasm") {
        return;
    }

    let target = env::var("TARGET").expect("TARGET env var must be set");
    let (variant, script_argument) = if env::var_os("CARGO_FEATURE_MEDIA_VIDEO").is_some() {
        (format!("video-{target}"), " --video")
    } else {
        (target, "")
    };
    let Some(prefix) = resolve_ffmpeg_prefix(&variant) else {
        panic!(
            "static FFmpeg archives for `{variant}` were not found; run `scripts/build_ffmpeg_static.sh{script_argument}` or set `AESOP_FENESTRA_FFMPEG_DIR`"
        );
    };

    let include_dir = prefix.join("include");
    let lib_dir = prefix.join("lib");
    for lib_name in [
        "libavformat.a",
        "libavcodec.a",
        "libswresample.a",
        "libavutil.a",
    ] {
        println!(
            "cargo:rerun-if-changed={}",
            lib_dir.join(lib_name).display()
        );
    }

    cc::Build::new()
        .file("src/media/ffmpeg_shim.c")
        .include(&include_dir)
        .flag_if_supported("-std=c11")
        .warnings(true)
        .compile("aesopfenestra_ffmpeg_shim");

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    for name in ["avformat", "avcodec", "swresample", "avutil"] {
        if msvc {
            println!("cargo:rustc-link-lib=static:+verbatim=lib{name}.a");
        } else {
            println!("cargo:rustc-link-lib=static={name}");
        }
    }
    match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => {
            println!("cargo:rustc-link-lib=m");
            println!("cargo:rustc-link-lib=pthread");
        }
        Ok("windows") => {
            println!("cargo:rustc-link-lib=bcrypt");
            println!("cargo:rustc-link-lib=d3d11");
            println!("cargo:rustc-link-lib=winmm");
        }
        _ => {}
    }
}
