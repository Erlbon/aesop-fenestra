# The browser build

[Back to README](../README.md)

This page is for developers. The browser build comes from WineDroid, and runs an APK in a web page.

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
