# Windows port: handover (10 Dec 2026, 12:25)

This is a record of the day the port was finished. The program was still called
WineDroid then, so the names, folders and links below are the old ones.

Read `docs/windows-port.md` first for the build, the design and the gated tests.

## State

- The port is in `main` through Erlbon/winedroid#1
  (https://github.com/Erlbon/winedroid/pull/1), merged 10 Dec at 12:14
  (merge commit `f5092ab`).
- Erlbon/winedroid is public since 10 Dec, 12:22 (the owner's call, after apps
  ran). GitHub Actions stay off.
- `cargo test --no-default-features --features jit,gpu,audio` on Windows 11
  x64: 1782 passed, 0 failed, 2 ignored (last run in the pre-push hook,
  10 Dec, 11:56 to 11:57).
- Release build of `winedroid.exe` with JIT, GPU and audio, without FFmpeg:
  builds (31.7 MB). Two F-Droid apps run in a window (W1).
- Memory: OpenCalc in WineDroid settles at about 66 MB working set, 44 MB
  private, 10 threads (10 Dec, 12:14 to 12:15).
- Hooks: `git config core.hooksPath .githooks` is set in the working clone.

## Done

- W1 (10 Dec, 11:46 to 11:56). The owner said yes to both downloads. Both
  F-Droid APKs ran in a real window on Windows 11 x64, driven by
  `WINEDROID_AUTOMATION_SCRIPT` with a scratch `WINEDROID_PREFIX`:
  - OpenCalc 3.2.0 (53): starts, 7+8 gives 15, 6x7 gives 42, the menu opens
    Settings; shared preferences and `files/` are written in the sandbox.
  - Little File Explorer 4.18 (20): lists shared storage, opens folders and
    goes back, shows Norwegian file names (`blåbær.txt`), reads host disk
    sizes, opens its menu and its New folder dialog.
  No Windows-only breakage found, so nothing was changed. Engine gaps seen,
  all in shared code with no Windows branch (same on every host as far as
  the code shows): OpenCalc's Settings list is drawn twice; Back from
  Settings does not return to the calculator; File Explorer's popup menu has
  no background; text typed into a dialog's EditText goes to the activity's
  field behind it, so New folder cannot be named; 16 Java/Android methods
  are reported missing (for example `Long.parseLong`, `DataInputStream`).
- W2. PR #1 out of draft and merged on the owner's yes (12:14); main pulled.
- W5. Upstream offers, each on the owner's yes:
  - the MediaCodec AAC tests without `media-ffmpeg`: issue
    sohzm/winedroid#31 (https://github.com/sohzm/winedroid/issues/31),
    10 Dec 12:18, with the `cfg_attr(..., ignore)` fix as a suggestion;
  - the Windows port as a whole: comment on sohzm/winedroid#8
    (https://github.com/sohzm/winedroid/issues/8), 10 Dec 12:22, linking the
    fork and offering a pull request when upstream takes contributions;
  - the `FileNotFoundException` wording: not offered separately (the owner's choice);
    it is part of the port offered on #8.
  Both posts say an AI assistant wrote them, posted with the owner's approval.
- W8. Scratch folder deleted (12:24).

## Open items

- W3. FFmpeg (`media-ffmpeg`) for MSVC: not built. Needs either building
  FFmpeg 7.1.1 static for MSVC or a prebuilt download (the owner's yes first). Not
  needed by the two apps tried.
- W4. Host clipboard on Windows: none (upstream has macOS only).
- W6. Default prefix location on Windows: now `HOME`, else
  `%USERPROFILE%\.winedroid\default`. `%LOCALAPPDATA%` is the Windows habit,
  but a program started from a Claude thread writes `%LOCALAPPDATA%` into the
  app's private copy, so `USERPROFILE` was kept. Roda can set
  `WINEDROID_PREFIX` anyway. The owner can choose another.
- W7. Three Windows tests that create real symlinks return early without
  Developer Mode (error 1314). The junction test always runs.
- W9. Watch sohzm/winedroid#31 and #8 for replies; open the pull request
  upstream only when they take outside contributions and the owner says yes.
- W10. The shared engine gaps from W1 (dialog text input, Settings drawn
  twice, Back from Settings, popup background) are upstream's; fixing them
  here or reporting them upstream is the owner's call.

## Decisions

- Native Windows x64 port, run by Roda as an outside engine under
  Spoke-Quadrum, never linked into Roda. Private repo first, made
  public on 10 Dec once apps ran. Repo name Erlbon/winedroid.
- Fork stays GPL-3.0-only; new dependencies must be GPL-3.0-compatible.
  Added: `windows-sys` 0.61 (MIT OR Apache-2.0).
- Sandbox design on Windows: held directory handles without
  `FILE_SHARE_DELETE` pin the path (tested: any open handle inside a folder
  blocks renaming it and its parents), links refused at every step. Not
  cap-std: it has no no-replace rename and would mean a second API.
- SQLite on Windows: SQLite's own Windows VFS on the pinned path, not a port of
  the Unix OFD-lock VFS.

## Next step

Hook WineDroid into Roda as an outside engine, or pick one of W3,
W4, W6, W10.
