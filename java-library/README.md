# Android's Java library, built into the program

Aesop Fenestra runs the plain Java of an app (`java.lang`, `java.util`, `java.io`, `java.time`, `java.math`, `java.nio.file`, `javax.xml` and more) on Android's own Java library, not on code we wrote ourselves. This folder holds that library: its source, the list of classes that go into the program, and the DEX file built from them.

- **Source of the library:** Android's `libcore` at tag `android-14.0.0_r11` (AOSP, `platform/libcore`), with our changes. All of it is in `src/`.
- **What the engine uses:** `classes.dex`. The engine builds it in with `include_bytes!` (`src/java_library.rs`). There is no separate file beside the program and no environment variable.
- **`classes.txt`:** the 2,410 classes that go into `classes.dex`, one per line. D8 adds 426 helper classes of its own (`D8$$SyntheticClass`), so the file holds 2,836 classes.
- **`src/`:** 1,761 Java files, one per class, in the folders of their packages. 1,105 of them are the source of the classes in `classes.txt`. The other 656 are only read by the compiler to know the types the first ones use; their classes do not go into the file.

## How to build `classes.dex`

You need a JDK 17 `javac` and `r8.jar` (R8, which contains D8). The file in this repo was built with Temurin 17.0.21.1 and D8 8.7.18.

    python scripts/build_java_library.py <javac or javac.exe> <r8.jar>

The script compiles the source files of the classes in `classes.txt` with `javac` (Java 17 source and target, only `java.base`, patched with `src/`), then puts exactly the classes of `classes.txt` through D8 (`--release --min-api 26 --android-platform-build`, every other compiled class as classpath). It writes `java-library/classes.dex`, works in a temporary folder, stops with an error if `javac` or D8 fails, and prints how many classes it wrote. With the tools above it gives the committed file byte for byte.

To take a class into the program, add its name to `classes.txt` and build again. Classes the engine implements itself in Rust do not belong in `classes.txt`.

## Licences

Every file keeps the licence header it came with. Counted on 25 December 2026 over the 1,761 files of `src/`:

| Files | Licence | What they are |
|---|---|---|
| 1,267 | GPL-2.0-only with the Classpath exception | OpenJDK as Android carries it (`ojluni`), and Android's `libcore` parts that use it |
| 94 | the same, and the author's public-domain notice (CC0) | `java.util.concurrent` (Doug Lea) |
| 80 | the same, and BSD-3-Clause | `java.time` (JSR-310) |
| 189 | Apache-2.0 | Android Open Source Project and Apache Harmony |
| 1 | Apache-2.0 and public domain | one file that carries both notices |
| 39 | W3C Software License (2002) | `org.w3c.dom` |
| 36 | public domain | SAX, `org.xml.sax` |
| 2 | MIT | kxml2: `KXmlParser`, `KXmlSerializer` |
| 5 | public domain, no licence text in the file | the XmlPull API, `org.xmlpull.v1`; its project says the API source is public domain |
| 1 | ICU licence (IBM's copyright line in the file, the text in `NOTICE`) | `libcore.icu.CollationKeyICU` |
| 47 | GPL-2.0-only with the Classpath exception, by the Aesop Fenestra authors | files we wrote: stand-ins and stubs so that the compiler has every type it needs, and `aesopfenestra.invoke` (see below), and `android.icu.text` for sorting, on Windows' own ICU |

The texts are in this folder (copies, except the BSD one, which is taken from the source headers):

- `LICENSE-GPL-2.0-with-Classpath-exception.txt`: from OpenJDK, as Android carries it
- `LICENSE-Apache-2.0.txt`
- `LICENSE-BSD-3-Clause-java.time.txt`: taken from the header of the `java.time` files; the nine copyright lines of those files, then the common text
- `LICENSE-W3C-Software-2002.txt`: the W3C Software Notice and License (2002), for the 39 files of `org.w3c.dom`
- `NOTICE`: Android's `libcore` NOTICE at the same tag (Apache Harmony, ICU, kxml2 and W3C notices)
- `NOTICE-ojluni`: the NOTICE of `ojluni`

## Our changes

93 of the files in `src/` are Android's files with changes of ours. Each of them says so right after its own licence header, in one line: `Changed by the Aesop Fenestra project, December 2026 (last change <date>): <what>`. Our changes are under the licence of the file they are in. The changes are small: `sun.misc.Unsafe` is read as `theUnsafe`, native functions are written in Java, the `java.util.concurrent` classes use `aesopfenestra.invoke.VarHandle` and `MethodHandles` (there is no `java.lang.invoke.VarHandle` in the engine), and the parts of the library that need ICU or its native code are cut down so that the compiler accepts them. Code that only works on Linux itself and that nothing in the engine can reach (raw memory addresses, `inotify`, the mount table) is left out. `SocketChannel` and `Selector` are Android's own classes (`sun.nio.ch.SocketChannelImpl`, `PollSelectorImpl`) on the engine's sockets: the files that reached for raw memory addresses read and write through byte arrays instead (`IOUtil`, `SocketDispatcher`, `PollArrayWrapper`; the direct-buffer helpers in `Util` throw `UnsupportedOperationException`), and the natives are in Rust. `ServerSocketChannel`, `DatagramChannel` and `Pipe` are not built yet: asking for one throws an `UnsupportedOperationException` that says so. The files cut down for ICU are only read by the compiler; their classes are not in `classes.dex`.

`aesopfenestra.invoke.VarHandle` and `MethodHandles` are ours: field and array access with the calls `java.util.concurrent` makes, on top of `sun.misc.Unsafe`.
