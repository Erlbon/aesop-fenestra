# Usage

[Back to README](../README.md)

The commands below assume `aesopfenestra` is on your `PATH`; when running from a
source checkout, use `./target/release/aesopfenestra` instead.

Commands
--------

Inspect an APK:

```sh
aesopfenestra inspect /path/to/app.apk
```

Run an APK (installs into the default prefix, then launches):

```sh
aesopfenestra /path/to/app.apk
```

Install an APK without launching it:

```sh
aesopfenestra install /path/to/app.apk
```

List installed packages:

```sh
aesopfenestra list
```

Launch an already-installed package from the prefix store:

```sh
aesopfenestra launch com.example.app
```

Commands for Roda (the Windows shell that runs Aesop Fenestra as an outside engine)
-----------------------------------------------------------------------------

A global `--prefix <dir>` goes before the command and wins over
`AESOP_FENESTRA_PREFIX`:

```sh
aesopfenestra --prefix "C:\Roda\Android" launch org.example.app
```

```sh
aesopfenestra version --json
aesopfenestra list --json
aesopfenestra inspect --json /path/to/app.apk
aesopfenestra icon org.example.app out.png --size 192
aesopfenestra launch --size phone|large|tablet|fullscreen org.example.app
aesopfenestra launch --fullscreen org.example.app
aesopfenestra launch --docked 0,32,367,754 org.example.app
aesopfenestra uninstall --keep-data org.example.app
aesopfenestra clear-data org.example.app
aesopfenestra clear-cache org.example.app
```

- `version --json` prints `{"version", "features"}`; the feature words are
  `prefix`, `list-json`, `inspect-json`, `icon`, `keep-data`, `size`,
  `app-identity`, `signer-check`, `clear-data`, `clear-cache`, `fullscreen`,
  `error-file`, `fdroid` (all six `fdroid` commands below are there) and
  `docked`.
- `list --json` and `inspect --json` give `package`, `label` (the app's own
  name as text, else the package), `version_name`, `version_code`,
  `launch_activity` and `source_size`. `list` adds `data_size` (bytes in the
  app's data folders, cache included). `inspect` adds `signer_sha256` (the
  SHA-256 of the signing certificate, as read from the APK's v3.1, v3, v2 or
  v1 signature) and `signer_scheme`. The signature is read, not verified.
- `icon` writes the launcher icon as PNG. Adaptive icons are drawn as a circle
  from their background and foreground layers; a legacy PNG or WebP icon is
  scaled. Vector layers support solid fills, strokes, groups and clip paths;
  gradient paths and framework icon resources are not drawn.
- `launch --size` sets the logical display of this run: `phone` is 420x760,
  `large` 480x900, `tablet` 800x1280.
- `launch --size fullscreen` (or `--fullscreen` alone) uses the landscape TV
  display, 960x540, and opens the window full screen. `--fullscreen` next to a
  named size keeps that size. The app window, nav bar included, is scaled
  evenly to fit the monitor and centred on black. `F11` or the button at the
  right of the nav bar switches between windowed and full screen at any time;
  the app's own display size does not change, only how it is shown. A maximised
  window is scaled the same way, and on Windows a window that is taller or wider
  than the free part of the screen opens smaller, in the same proportions. A
  scaled window does not use the direct-GPU present path, and the screenshot
  flash is skipped.
- `launch --docked x,y,width,height` opens the window for a program that shows
  it inside its own window: no title bar, no taskbar button, not made the active
  window, its inner size width by height at x,y on the virtual screen, in
  device pixels (x and y may be negative; width and height above 0). The app
  window is scaled evenly into that size and centred on black, as when
  maximised. The program that docks it moves and sizes it from outside after
  that. The nav bar has no full-screen button while the window is docked. On
  Windows, the window message registered as `AesopFenestra.Undock` (posted to the
  window) gives the window its title bar, its taskbar button, its own size and
  its full-screen button back, and ends the docked state.
- `launch --error-file <path>` writes the error to that file when the app cannot
  start or stops on an error, for a program that starts apps without a console.
- The window title is the app's label and its icon is the app's icon. The
  process gets the Windows app identity `Roda.Android.<package>`.
- Installing an APK over a package signed by a different certificate is
  refused, with both certificate digests in the message.
- `uninstall --keep-data` removes the app but leaves its `data` and
  `data_de` folders, which a later install of the same package picks up.
- `aesopfenestraw.exe` is the same program built for the Windows GUI subsystem
  (no console window), for shortcuts.

F-Droid
-------

`aesopfenestra fdroid` searches F-Droid's list of apps and installs from it.
The list is downloaded once with `refresh` and kept under the prefix in
`fdroid/`; `search`, `info` and `updates` read that copy and never use the
network. Only `refresh`, `get` and `images` talk to f-droid.org, so a caller can
ask the user before it runs one of them.

```sh
aesopfenestra fdroid refresh
aesopfenestra fdroid search [words] [--locale nb-NO] [--limit 50] [--offset 0]
aesopfenestra fdroid info org.example.app [--locale nb-NO]
aesopfenestra fdroid updates [--locale nb-NO]
aesopfenestra fdroid get org.example.app [--version-code 12]
aesopfenestra fdroid images org.example.app org.example.other [--screenshots] [--locale nb-NO]
```

- Every command answers with JSON. The first line of stdout is the whole
  answer; read only that line. A failure prints
  `{"error":{"code","message"}}` on stdout and exits with status 1, and the
  last line on stderr is `error: <message>`.
- The error `code` is one of: `offline`, `server`, `gone`, `truncated`,
  `index_signature`, `index_rollback`, `index_stale`, `index_format`,
  `hash_mismatch`, `apk_mismatch`, `signer_mismatch`, `not_found`,
  `incompatible`, `downgrade`, `no_launcher`, `no_index`, `busy`, `disk`,
  `install_failed` and `usage`.
- `refresh`, `get` and `images` print progress on stderr, one JSON line each,
  at most ten a second: `{"progress":"download","done":1,"total":9}`. The
  steps are `download`, `check`, `store` and `install`. `get` is safe to stop
  until its `install` line; after it, the app is being written.
- The list is verified against F-Droid's signing key before it is used. A
  second `refresh`, `get` or `images` while one runs gets `busy`.
- `search` and `info` give the local path of the icon (`icon`) and of each
  screenshot (`path`) once `images` has stored it, otherwise `null`.
- `get` picks the newest stable version that fits this Android level and the
  installed app's signing key, or the version in `--version-code`. It refuses
  before downloading when the version is blocked (`incompatible`, or
  `signer_mismatch` when the installed app's key is not one F-Droid lists for
  that version), older than the installed one (`downgrade`) or the list is too
  old (`index_stale`). The downloaded file must match the list's size and
  SHA-256, be the package and version code asked for, be signed by a key the
  list names and by the installed app's key, and have one launch activity.
  Only then is it installed; if any check fails the installed app is not
  touched, and the downloaded file is deleted either way. An update keeps the
  app's data. The answer is `package`, `label`, `version_name`,
  `version_code`, `updated_from` (the version code that was installed, else
  `null`), `changed` (false when the same version code was installed again),
  `signer_sha256` and `google_services` (`none_found` or `possible`).
- `images` takes one or more packages and answers
  `{"images":[{"package","kind","id","path"}],"failed":[]}`. `kind` is `icon`
  or `screenshot` and `id` is the picture's SHA-256. A picture that cannot be
  fetched or fails its hash goes in `failed` as
  `{"package","kind","id","error":{"code","message"}}` and the others still
  come through; a package F-Droid does not list is there with `kind` and `id`
  `null`. Pictures already stored are not downloaded again.

Display configuration
---------------------

The prefix config at `~/.aesopfenestra/default/config.json` owns the logical Android
display size. Both dimensions are required when `display` is present:

```json
{
  "ui_mode": "system",
  "frame_rate": "host",
  "display": {
    "width": 420,
    "height": 760
  }
}
```

The default is `420x760`. Width and height must each be from 1 through 4096,
and their product must not exceed 2,097,152 logical pixels. The configured size
drives Android display metrics, configuration and resource selection, layout,
input coordinates, rendering, and the host surface as one immutable session
value.

Uninstall a package:

```sh
aesopfenestra uninstall com.example.app
```

Browser build
-------------

The browser target uses Emscripten so the existing Skia renderer can run on
WebAssembly. Install Emscripten with `emcc` on `PATH`, then install the Rust
target and build the web bundle:

```sh
rustup target add wasm32-unknown-emscripten
scripts/build_web.sh
```

The build script downloads rust-skia's matching Emscripten archive on its first
run and writes `aesopfenestra.js` and `aesopfenestra_web.wasm` under `web/dist`. Serve
the directory over HTTP and open the printed local URL:

```sh
python3 -m http.server 4173 --directory web
```

Choose or drop an APK in the page. The browser build runs DEX through the
interpreter, presents Skia frames on the canvas, and routes pointer, wheel, and
keyboard input through the same activity session used by native hosts. App data
currently lives in Emscripten's in-memory filesystem and is lost on reload.
Cranelift JIT and Android native `.so` execution are not available in the
browser; reaching native code returns an explicit missing-primitive error.
The browser phone defaults to a `420x910` logical display. Add a display query,
for example `?display=360x800`, to choose another valid size without adding page
controls.

Run the generated-module smoke, or include an APK for the end-to-end APK path:

```sh
node scripts/test_web_runtime.mjs
node scripts/test_web_runtime.mjs /path/to/app.apk
```

Installed packages live under the prefix (`~/.aesopfenestra/default/apps/<package>`).
Apps also share an emulated external storage volume at
`~/.aesopfenestra/default/storage` (the guest `/storage/emulated/0`), holding the
standard public directories (`Download`, `Documents`, `DCIM`, ...) plus per-app
`Android/data/<package>` directories. An app only ever sees this volume, never
the host's real home directory.

While an app window is focused, pressing the screenshot shortcut (Command+S on
macOS) saves the current frame as a PNG into the emulated
`Pictures/Screenshots` directory, mirroring Android, and plays a brief on-top
confirmation flash. The capture is the clean app frame and the flash never
touches the running app. (Currently implemented on the macOS window backend.)

Profile an APK launch with runtime timing traces:

```sh
scripts/profile_apk.sh /path/to/app.apk
```

Check runtime prerequisites:

```sh
aesopfenestra runtime-check
```

Probe host ART availability:

```sh
aesopfenestra art-probe
```
