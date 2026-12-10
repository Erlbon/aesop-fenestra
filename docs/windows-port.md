# Native Windows build (x86_64-pc-windows-msvc)

Status of the Windows x64 port in this fork. Upstream builds for macOS, Linux
and WebAssembly only.

## Build and test

Needs Rust stable for `x86_64-pc-windows-msvc` and the Visual Studio Build
Tools with the C++ workload.

The default features include `media-ffmpeg`, which links a static FFmpeg
7.1.1. Build it once with MSVC; this needs MSYS2 (`C:\msys64`, or set
`WINEDROID_MSYS2_ROOT`) with `make` and `diffutils`:

```powershell
.\scripts\build_ffmpeg_static.ps1
```

The wrapper loads `vcvars64.bat` and runs `scripts/build_ffmpeg_static.sh`
in MSYS2's bash, which configures FFmpeg with `--toolchain=msvc`. It
downloads `ffmpeg-7.1.1.tar.xz` (11 MB, SHA-256 checked) into
`%USERPROFILE%\.cache\winedroid-ffmpeg\tarballs` and installs the build next
to it (about 8 minutes; the archives are about 7.5 MB). The build is LGPL 2.1
or later, with no external libraries. Without `nasm` on the PATH the x86
assembly is left out. `WINEDROID_FFMPEG_DIR` points `build.rs` at another
prefix.

```powershell
cargo build --release --bin winedroid
cargo test --no-default-features --features jit,gpu,audio,media-ffmpeg
.\target\release\winedroid.exe path\to\app.apk
```

Without FFmpeg, turn the default features off and name the rest:
`--no-default-features --features jit,gpu,audio`.

App data lives in `%USERPROFILE%\.winedroid\default` (`HOME` wins when it is
set). Set `WINEDROID_PREFIX` to use another folder.

Git hooks: run `git config core.hooksPath .githooks` once per clone.
`pre-commit` refuses control characters, private drive paths and unformatted
Rust, and runs `cargo check --all-targets`; `pre-push` runs the test suite.
Both use `--no-default-features --features jit,gpu,audio` unless
`WINEDROID_HOOK_FEATURES` names other features.

## What changed for Windows

| Area | Unix | Windows |
| --- | --- | --- |
| App sandbox file access (`capability_fs`) | `openat`-family calls on held directory descriptors (`rustix`) | `src/capability_fs_windows.rs`: held directory handles opened without `FILE_SHARE_DELETE`, paths joined from the handle's final path, links refused at every step |
| SQLite on the sandbox | own VFS with OFD byte-range locks (`src/capability_sqlite.rs`) | `src/capability_sqlite_windows.rs`: SQLite's built-in Windows VFS on the pinned path |
| JIT code memory | `mmap` / `mprotect` | `VirtualAlloc` / `VirtualProtect` + `FlushInstructionCache` |
| CPU usage in automation profiles | `getrusage` | `GetProcessTimes`; cycles from `QueryProcessCycleTime` |
| `UUID.randomUUID` | `/dev/urandom` | `BCryptGenRandom` (system RNG) |
| Guest `FileNotFoundException` text | host `strerror` text | bionic wording mapped from the error kind |
| Default prefix | `$HOME/.winedroid/default` | `HOME`, else `USERPROFILE` |
| FFmpeg (`media-ffmpeg`) | `scripts/build_ffmpeg_static.sh`; `-l static=avcodec` and so on | same script in MSYS2 with `--toolchain=msvc`, started by `build_ffmpeg_static.ps1`; the `libav*.a` archives linked by file name (`+verbatim`), plus `bcrypt` |

### Why path-based access is safe on Windows

Windows refuses to rename or delete a folder while any handle inside it is
open, and refuses to rename or delete the folder itself while a handle opened
without `FILE_SHARE_DELETE` is held. A held capability directory therefore pins
its whole path from the volume root, and a path built from it names the same
folder for as long as the handle lives. Each step down is opened with
`FILE_FLAG_OPEN_REPARSE_POINT` and refused if it is a symlink or junction, and
leaf files are opened the same way, so a link cannot redirect an app outside
its sandbox. Component names may not contain `/`, `\` or `:` (no separators,
drive letters or alternate data streams). Paths use the `\\?\` form, so names
such as `CON` or a trailing dot are not rewritten.

The Unix tests that swap a held folder for a symlink do not apply: on Windows
the swap itself fails, which the Windows tests check instead.

## Tests

`cargo test --no-default-features --features jit,gpu,audio` passes on Windows
11 x64. Tests gated off Windows (they create Unix symlinks or use Unix-only
APIs, and were already `#[cfg(unix)]` upstream unless noted):

- `src/capability_fs.rs` and `src/capability_sqlite.rs` test modules (whole
  modules are Unix-only; Windows has its own tests in the `_windows` files)
- symlink escape tests in `guest_filesystem.rs`, `install.rs`,
  `external_storage.rs`, `host_window/session.rs`,
  `dex_run/tests/android_content_storage.rs` and `dex_run/tests/java_io.rs`
- `java_io.rs` read-only permission test (Unix mode bits)

Ignored when the `media-ffmpeg` feature is off, on any host:
`audio_record_and_media_codec_contract` and
`edit_text_live_editable_date_format_audio_record_and_media_codec_contracts`
(they need the FFmpeg AAC encoder).

Three Windows tests create real symlinks and return early when the host does
not allow it (Developer Mode off and not elevated, error 1314). The junction
test always runs, since junctions need no privilege.

## Apps tried

On 10 Dec 2026, Windows 11 x64, release build with `jit,gpu,audio`:

- OpenCalc 3.2.0 (F-Droid build 53): runs in a window; sums, the menu and
  Settings work, and preferences are saved in the sandbox.
- Little File Explorer 4.18 (F-Droid build 20): runs; browses shared storage,
  including non-ASCII file names, and opens its menu and dialogs.

The gaps seen there (Settings drawn twice, Back from Settings, popup menu
background, typing into a dialog's text field) are in shared engine code, not
in the Windows layer.

## Known gaps

- FFmpeg on Windows is built without its x86 assembly unless `nasm` is on
  the PATH.
- Host clipboard: macOS only upstream; nothing on Windows (or Linux).
- File names are case-insensitive on NTFS, while Android's are not.
- Directory `fsync` has no Windows counterpart and is not attempted.
- An app cannot rename or delete a folder while WineDroid holds a capability
  on it or inside it (Linux allows this).
