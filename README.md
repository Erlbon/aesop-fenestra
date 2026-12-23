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
Expect missing Android functions.

## Use it

```powershell
aesopfenestra install C:\path\to\app.apk
aesopfenestra list
aesopfenestra launch org.example.app
aesopfenestra uninstall org.example.app
```

`aesopfenestraw.exe` is the same program without a console window, for
shortcuts.

App data lives in `%USERPROFILE%\.aesopfenestra\default`. Set
`AESOP_FENESTRA_PREFIX` to use another folder. See [usage](docs/usage.md) for all
commands, window sizes and settings.

The signature inside an APK is read, not verified. Only install APKs from a
source you trust.

## Build it

See [the Windows build guide](docs/windows-port.md) and
[the architecture](docs/architecture.md). Read the
[contributing guide](CONTRIBUTING.md) and the
[agent instructions](AGENTS.md) before changing how apps run.

## Licence

[GPL-3.0-only](LICENSE), like the original. Third-party components keep their
own licences; see [third-party notices](THIRD_PARTY_NOTICES.md).

Android is a trademark of Google LLC. Aesop Fenestra is not made or endorsed by
Google, the Android Open Source Project or the WineDroid project.
