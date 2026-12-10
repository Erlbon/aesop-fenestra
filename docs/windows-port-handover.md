# Windows port: handover (10 Dec 2026, 11:17)

Read `docs/windows-port.md` first for the build, the design and the gated tests.

## State

- Branch `windows-port`, commit `7cebda3` plus this handover, pushed to
  `origin` (Erlbon/winedroid, private, Actions off).
- Draft pull request: Erlbon/winedroid#1 (https://github.com/Erlbon/winedroid/pull/1),
  not merged, not in main.
- `cargo test --no-default-features --features jit,gpu,audio` on Windows 11
  x64: 1782 passed, 0 failed, 2 ignored (10 Dec, 11:07 to 11:09; again in the
  pre-push hook at 11:16).
- Release build of `winedroid.exe` with JIT, GPU and audio, without FFmpeg:
  builds (11:12 to 11:14, 31.7 MB) and `winedroid.exe list` runs against an
  empty prefix. Two F-Droid apps run in a window (W1).
- Hooks: `git config core.hooksPath .githooks` is set in the working clone.

## Open items

- W1. Done (10 Dec, 11:46 to 11:56). Erlend said yes to both downloads. Both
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
- W2. After W1: take PR #1 out of draft, then ask Erlend for approval to merge
  (`gh pr merge 1 --merge --repo Erlbon/winedroid`), pull main.
- W3. FFmpeg (`media-ffmpeg`) for MSVC: not built. Needs either building
  FFmpeg 7.1.1 static for MSVC or a prebuilt download (his yes first). Decide
  whether it is worth it after W1.
- W4. Host clipboard on Windows: none (upstream has macOS only).
- W5. List of changes to offer upstream, for Erlend after W1; post nothing
  without his yes for each one (upstream has paused outside contributions):
  - the two MediaCodec AAC tests fail on any host without `media-ffmpeg`;
    `cfg_attr(..., ignore)` fixes it;
  - the Windows port as a whole, once apps run;
  - possibly the bionic error wording for `FileNotFoundException`.
- W6. Default prefix location on Windows: now `HOME`, else
  `%USERPROFILE%\.winedroid\default`. `%LOCALAPPDATA%` is the Windows habit,
  but a program started from a Claude thread writes `%LOCALAPPDATA%` into the
  app's private copy, so `USERPROFILE` was kept. Roda can set
  `WINEDROID_PREFIX` anyway. His choice if he wants another.
- W7. Three Windows tests that create real symlinks return early without
  Developer Mode (error 1314). The junction test always runs.
- W8. Delete the scratch folder for this task when done.

## Decisions

- 2598B: native Windows x64 port, run by Roda as an outside engine under
  Spoke-Quadrum, never linked into Roda. 2599B: private repo first. 2600A:
  repo name Erlbon/winedroid.
- Fork stays GPL-3.0-only; new dependencies must be GPL-3.0-compatible.
  Added: `windows-sys` 0.61 (MIT OR Apache-2.0).
- Sandbox design on Windows: held directory handles without
  `FILE_SHARE_DELETE` pin the path (tested: any open handle inside a folder
  blocks renaming it and its parents), links refused at every step. Not
  cap-std: it has no no-replace rename and would mean a second API.
- SQLite on Windows: SQLite's own Windows VFS on the pinned path, not a port of
  the Unix OFD-lock VFS.
- Decision card numbers 2601 to 2609 are claimed for this port; none used yet,
  next is 2601.

## Next step

W2: PR #1 out of draft; ask Erlend to merge it. Then put W5 (upstream offers)
to him, one item at a time.
