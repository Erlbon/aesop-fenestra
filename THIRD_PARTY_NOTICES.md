# Third-party notices

These notices cover third-party material included in this repository.
Cargo dependencies retain their own licenses; distributions of native binaries
or the WebAssembly demo must also include the notices required by their bundled
components.

## Roboto fonts

`assets/fonts/Roboto-Regular.ttf` and `assets/fonts/Roboto-Bold.ttf` are licensed
under the Apache License, Version 2.0.

The font files contain: Copyright 2011 Google Inc. All Rights Reserved.
The accompanying attribution states: Copyright 2011 The Roboto Project Authors.

See the [font attribution](assets/fonts/LICENSE.txt) and the
[full Apache-2.0 license](assets/fonts/LICENSE-APACHE.txt).

## FxHash

`src/fxhash.rs` adapts the FxHash mixing scheme from
[`rustc-hash` 1.1.0, `src/lib.rs`](https://github.com/rust-lang/rustc-hash/blob/6fc9a706a9312ee801c7e77ca06c0782fa9eadef/src/lib.rs).
Our implementation uses a fixed 64-bit state, little-endian byte chunks, and
zero-padded tail processing.

We use the upstream code under its MIT license, reproduced below.

Copyright 2015 The Rust Project Developers.

```text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

## TLS stack (rustls)

`javax.net.ssl` is implemented on [rustls](https://github.com/rustls/rustls) 0.23 with
the `ring` crypto backend and the Mozilla CA roots from `webpki-roots`. These crates
are Cargo dependencies and retain their own licenses; native binary distributions must
include the license texts that ship with each crate:

| Crate | License |
| --- | --- |
| `rustls` 0.23 | Apache-2.0 OR ISC OR MIT |
| `rustls-webpki` 0.103 | ISC |
| `rustls-pki-types` 1 | MIT OR Apache-2.0 |
| `ring` 0.17 | Apache-2.0 AND ISC (also carries BoringSSL/OpenSSL-derived code under its own terms) |
| `untrusted` 0.9 | ISC |
| `subtle` 2 | BSD-3-Clause |
| `zeroize` 1 | Apache-2.0 OR MIT |
| `getrandom` 0.2 | MIT OR Apache-2.0 |
| `webpki-roots` 1 | CDLA-Permissive-2.0 (the data is the Mozilla CA certificate list) |

The test-only certificate and key under `src/dex_run/tests/fixtures/tls/` were generated
for the TLS contract tests and are not used by the runtime.

## Android's Java library (`java-library/`)

The plain Java of an app (`java.lang`, `java.util`, `java.io`, `java.time`, `java.math`, `java.nio.file`, `javax.xml` and more) runs on Android's own Java library, compiled into one DEX file that is built into the program (`java-library/classes.dex`).

- **What:** Android's `libcore` (AOSP, `platform/libcore`) at tag `android-14.0.0_r11`: OpenJDK as Android carries it (`ojluni`), Apache Harmony, and Android's own `libcore`, with changes of ours. Every changed file says so right after its own licence header. 47 files are ours (stand-ins and stubs, sorting on Windows' ICU, and `aesopfenestra.invoke`), under GPL-2.0-only with the Classpath exception.
- **Where the source is:** `java-library/src` in this repository (1,752 files, as compiled), with `java-library/classes.txt` and `scripts/build_java_library.py`, which build `classes.dex` from them. `java-library/README.md` explains how.
- **Licences:** GPL-2.0-only with the Classpath exception for most files (some also carry CC0 or BSD-3-Clause notices of their authors: `java.util.concurrent`, `java.time`); Apache-2.0 for Android's and Apache Harmony's own code; the W3C Software License (2002) for `org.w3c.dom`; public domain for SAX and the XmlPull API; MIT for kxml2; the ICU licence for one file (`libcore.icu.CollationKeyICU`).
- **Licence texts and notices** in `java-library/` (the BSD-3-Clause text is the one in the headers of the `java.time` files): `LICENSE-GPL-2.0-with-Classpath-exception.txt`, `LICENSE-Apache-2.0.txt`, `LICENSE-BSD-3-Clause-java.time.txt`, `LICENSE-W3C-Software-2002.txt`, `NOTICE` (Android's `libcore` NOTICE) and `NOTICE-ojluni`.
