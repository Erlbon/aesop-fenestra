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
aesopfenestra uninstall --keep-data org.example.app
aesopfenestra clear-data org.example.app
aesopfenestra clear-cache org.example.app
```

- `version --json` prints `{"version", "features"}`; the feature words are
  `prefix`, `list-json`, `inspect-json`, `icon`, `keep-data`, `size`,
  `app-identity`, `signer-check`, `clear-data`, `clear-cache`, `fullscreen` and
  `error-file`.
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
