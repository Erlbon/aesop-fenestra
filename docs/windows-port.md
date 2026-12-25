# Native Windows build (x86_64-pc-windows-msvc)

Status of the Windows x64 port in this fork. Upstream builds for macOS, Linux
and WebAssembly only.

## Build and test

Needs Rust stable for `x86_64-pc-windows-msvc` and the Visual Studio Build
Tools with the C++ workload.

The default features include `media-ffmpeg`, which links a static FFmpeg
7.1.1. Build it once with MSVC; this needs MSYS2 (`C:\msys64`, or set
`AESOP_FENESTRA_MSYS2_ROOT`) with `make` and `diffutils`:

```powershell
.\scripts\build_ffmpeg_static.ps1
```

The wrapper loads `vcvars64.bat` and runs `scripts/build_ffmpeg_static.sh`
in MSYS2's bash, which configures FFmpeg with `--toolchain=msvc`. It
downloads `ffmpeg-7.1.1.tar.xz` (11 MB, SHA-256 checked) into
`%USERPROFILE%\.cache\aesopfenestra-ffmpeg\tarballs` and installs the build next
to it (about 8 minutes; the archives are about 7.5 MB). The build is LGPL 2.1
or later, with no external libraries. Without `nasm` on the PATH the x86
assembly is left out. `AESOP_FENESTRA_FFMPEG_DIR` points `build.rs` at another
prefix.

```powershell
cargo build --release --bin aesopfenestra
cargo test --no-default-features --features jit,gpu,audio,media-ffmpeg
.\target\release\aesopfenestra.exe path\to\app.apk
```

Without FFmpeg, turn the default features off and name the rest:
`--no-default-features --features jit,gpu,audio`.

Apps get H.264 and HEVC video decoders only in a build of your own. Releases
leave them out, and `package_windows.ps1` refuses an exe that holds one. Build
the second FFmpeg, then turn the feature on:

```powershell
.\scripts\build_ffmpeg_static.ps1 --video
cargo build --release --features media-video --bin aesopfenestra
```

App data lives in `%USERPROFILE%\.aesopfenestra\default`. `HOME` is ignored on
Windows, so the folder does not move with the shell that starts Aesop Fenestra
(Git Bash, Cygwin, or a `HOME` set to a network drive). Set
`AESOP_FENESTRA_PREFIX` to use another folder. Not `%LOCALAPPDATA%`: a program
started from inside the Claude desktop app writes `%LOCALAPPDATA%` into the
app's private copy, so a test run there and a run of your own would see
different data (decision 2605B).

Git hooks: run `git config core.hooksPath .githooks` once per clone.
`pre-commit` refuses control characters, private drive paths and unformatted
Rust, and runs `cargo check --all-targets`; `pre-push` runs the test suite.
Both use `--no-default-features --features jit,gpu,audio` unless
`AESOP_FENESTRA_HOOK_FEATURES` names other features.

## Release package

`scripts/package_windows.ps1 -OutDir <folder>` builds both programs from a
clean commit and writes `aesopfenestra-<version>-win64.zip` and `SHA256SUMS`. The
C and C++ runtime is linked in (`+crt-static`), so the programs run on a PC
without the Visual C++ runtime. There is no prebuilt Skia for that, so Skia is
built from source, which needs LLVM (`clang-cl` and `libclang`), GN and Ninja.

Run it after `build_ffmpeg_static.ps1`, from a shell with `vcvars64.bat`
loaded, and set these first:

| Variable | Points at |
| --- | --- |
| `LLVM_HOME`, `LIBCLANG_PATH` | an unpacked LLVM (22.1.8 was used), and its `bin` |
| `SKIA_SOURCE_DIR` | https://github.com/rust-skia/skia at the tag in the `skia-bindings` crate's `Cargo.toml` (`m148-0.97.0`), with `expat`, `libjpeg-turbo`, `libpng`, `wuffs` and `zlib` in `third_party/externals` at the commits its `DEPS` file names |
| `SKIA_GN_COMMAND` | `gn.exe`, the revision named in Skia's `bin/fetch-gn` |
| `SKIA_NINJA_COMMAND` | `ninja.exe`; the Visual Studio Build Tools have one with their CMake |

## What changed for Windows

| Area | Unix | Windows |
| --- | --- | --- |
| App sandbox file access (`capability_fs`) | `openat`-family calls on held directory descriptors (`rustix`) | `src/capability_fs_windows.rs`: held directory handles opened without `FILE_SHARE_DELETE`, paths joined from the handle's final path, links refused at every step |
| SQLite on the sandbox | own VFS with OFD byte-range locks (`src/capability_sqlite.rs`) | `src/capability_sqlite_windows.rs`: SQLite's built-in Windows VFS on the pinned path |
| JIT code memory | `mmap` / `mprotect` | `VirtualAlloc` / `VirtualProtect` + `FlushInstructionCache` |
| CPU usage in automation profiles | `getrusage` | `GetProcessTimes`; cycles from `QueryProcessCycleTime` |
| `UUID.randomUUID` | `/dev/urandom` | `BCryptGenRandom` (system RNG) |
| Guest `FileNotFoundException` text | host `strerror` text | bionic wording mapped from the error kind |
| Default prefix | `$HOME/.aesopfenestra/default` | `%USERPROFILE%\.aesopfenestra\default`; `HOME` ignored |
| FFmpeg (`media-ffmpeg`) | `scripts/build_ffmpeg_static.sh`; `-l static=avcodec` and so on | same script in MSYS2 with `--toolchain=msvc`, started by `build_ffmpeg_static.ps1`; the `libav*.a` archives linked by file name (`+verbatim`), plus `bcrypt` |
| Host clipboard (`src/host_clipboard.rs`) | macOS: `pbcopy` / `pbpaste`; Linux: none | `CF_UNICODETEXT` through `OpenClipboard` / `SetClipboardData` / `GetClipboardData`; `\n` written as `\r\n`, `\r\n` read as `\n` |

### Host clipboard

Plain text goes both ways. Copy or Cut in an Android text field (Ctrl+C,
Ctrl+X, or the app's own menu), `ClipboardManager.setPrimaryClip` and
`setText` put the first item's text on the Windows clipboard.
`getPrimaryClip`, `getText`, `hasPrimaryClip` and Paste (Ctrl+V) read it
back, so text copied in any Windows program pastes into the app. As on
Android, there is one clipboard: a later copy in Windows replaces the app's
own clip, and Windows content with no text (a picture, a file) means no clip.
`clearPrimaryClip` empties the Windows clipboard.

The host clipboard is off in headless and automated runs
(`AESOP_FENESTRA_HEADLESS`, `AESOP_FENESTRA_AUTOMATION_SCRIPT`), so a test run cannot
overwrite what the user copied. `AESOP_FENESTRA_HOST_CLIPBOARD=1` turns it on
anyway, `0` turns it off everywhere; any other value is reported and ignored.
Unit tests never touch it. The one test that uses the real Windows clipboard
is ignored by default:

```powershell
cargo test --no-default-features --features jit,gpu,audio real_windows_clipboard_round_trip -- --ignored
```

Not done: images and other formats, and `OnPrimaryClipChangedListener` for
copies made outside the app (listeners hear only the app's own copies).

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

Ignored on Windows unless asked for (decision 2606A):
`final_symlink_is_rejected` and
`capability_connection_rejects_a_database_symlink`. They create real file
symlinks, which needs Developer Mode or an elevated shell (otherwise error
1314). Run them with `cargo test --no-default-features --features
jit,gpu,audio -- --ignored` on a host that has the right; without it they
fail instead of passing. They are the only tests of the refusal of a symlink
as the final file. The junction test always runs, since junctions need no
privilege, but it covers only the folders along the path.

## Apps tried

On 10 Dec 2026, Windows 11 x64, release build with `jit,gpu,audio`:

- OpenCalc 3.2.0 (F-Droid build 53): runs in a window; sums, the menu and
  Settings work, and preferences are saved in the sandbox. Clipboard, run
  headless with `AESOP_FENESTRA_HOST_CLIPBOARD=1`: `12×3+6` put on the Windows
  clipboard pastes into the input with Ctrl+V and shows 42; after `=`,
  Ctrl+A and Ctrl+C leave `42` on the Windows clipboard.
- Little File Explorer 4.18 (F-Droid build 20): runs; browses shared storage,
  including non-ASCII file names, and opens its menu and dialogs.

The gaps seen there (Settings drawn twice, Back from Settings, popup menu
background, typing into a dialog's text field) are in shared engine code, not
in the Windows layer.

## Known gaps

- FFmpeg on Windows is built without its x86 assembly unless `nasm` is on
  the PATH.
- Host clipboard: plain text only (see above); none on Linux.
- File names are case-insensitive on NTFS, while Android's are not.
- Directory `fsync` has no Windows counterpart and is not attempted.
- An app cannot rename or delete a folder while Aesop Fenestra holds a capability
  on it or inside it (Linux allows this).
