# Aesop Fenestra

*This isn't the android you were looking for.*

Aesop Fenestra runs Android apps on Windows, each in its own window. There is no
emulator and no Android system to start: it opens the app's APK file and does
the work Android would have done.

The name is AOSP, the Android Open Source Project, said out loud, and
*fenestra*, Latin for "window".

**A changed version of WineDroid.** Aesop Fenestra is built on
[WineDroid](https://github.com/sohzm/winedroid) by Soham Bharambe, and has been
developed separately since 10 December 2026. The original runs on macOS, Linux
and in the browser. This version is developed and tested on Windows 11 x64.
Please report problems with it here, not to the original project.

**Early development.** Some apps run, others start and then fail in places.
Many Android functions are still missing.

## Download

Get `aesopfenestra-<version>-win64.zip` from the
[latest release](https://github.com/Erlbon/aesop-fenestra/releases/latest), and
unpack it into a folder of its own. You need Windows 11 x64 and nothing else.

The programs are not signed, so Windows can ask before it runs them. The release
page tells which apps have been tried, and what does not work yet.

## Use it

Only install APK files from a source you trust. The signature inside an APK file
is read, not verified.

> [!WARNING]
> `uninstall` also deletes the app's data. It does not ask first, and you can't
> undo it. To keep the data, use `uninstall --keep-data`.

```powershell
aesopfenestra install C:\path\to\app.apk
aesopfenestra list
aesopfenestra launch org.example.app
aesopfenestra uninstall org.example.app
```

`aesopfenestraw.exe` is the same program without a console window, for
shortcuts.

Your apps and their data are in `%USERPROFILE%\.aesopfenestra\default`.

- [Use Aesop Fenestra](docs/usage.md): all the commands, F-Droid, window sizes,
  keys and settings.
- [Commands for other programs](docs/commands-for-programs.md): for a program
  that starts Aesop Fenestra, as [Roda](https://github.com/Erlbon/Roda) does.

## Build it

See [the Windows build guide](docs/windows-port.md) and
[the architecture](docs/architecture.md). There is also a
[browser build](docs/web-build.md). Read the
[contributing guide](CONTRIBUTING.md) and the
[agent instructions](AGENTS.md) before changing how apps run.

## Questions and problems

[Open an issue](https://github.com/Erlbon/aesop-fenestra/issues). Name the app
and its version, and what you did.

## Licence

[GPL-3.0-only](LICENSE), like the original. Third-party components keep their
own licences; see [third-party notices](THIRD_PARTY_NOTICES.md).

Android is a trademark of Google LLC. Aesop Fenestra is not made or endorsed by
Google, the Android Open Source Project or the WineDroid project.
