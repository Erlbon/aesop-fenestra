# Use Aesop Fenestra

[Back to README](../README.md)

You use Aesop Fenestra from a terminal. Open one in the folder that holds `aesopfenestra.exe`. In PowerShell, write
`.\aesopfenestra` instead of `aesopfenestra`, or add the folder to your `PATH`.

## Install and start an app

Only install APK files from a source you trust. When you install an APK file yourself, its signature is read, not verified.

| To do this | Use this command |
|---|---|
| Look at an APK file without installing it | `aesopfenestra inspect C:\path\to\app.apk` |
| Install an app | `aesopfenestra install C:\path\to\app.apk` |
| See your apps, with their package names | `aesopfenestra list` |
| Start an app | `aesopfenestra launch org.example.app` |
| Install and start in one step | `aesopfenestra C:\path\to\app.apk` |

To update an app, install the newer APK file. The app keeps its data. If someone else signed the new file, the update is refused.

> [!WARNING]
> Don't install an older version from a file over a newer one. Nothing stops you, and the older version may not be able to
> read the app's data.

`aesopfenestraw.exe` is the same program without a console window. Use it for shortcuts.

## Get apps from F-Droid

[F-Droid](https://f-droid.org) is a collection of free and open-source Android apps.

1. Get the list of apps. It is a download of about 80 MB:

   ```powershell
   aesopfenestra fdroid refresh
   ```

2. Search the list:

   ```powershell
   aesopfenestra fdroid search calculator
   ```

3. Install an app, or update it:

   ```powershell
   aesopfenestra fdroid get org.example.app
   ```

The app is checked against F-Droid's signed list before it is installed. `aesopfenestra fdroid updates` shows which of your
apps have a newer version. The answers are in JSON, because other programs read them too.

Only `refresh`, `get` and `images` contact f-droid.org. For all the options, see
[the commands for other programs](commands-for-programs.md#f-droid).

## Remove an app or its data

> [!WARNING]
> `uninstall` and `clear-data` delete the app's data at once. They don't ask first, and you can't undo them.
> To remove an app but keep its data, use `uninstall --keep-data`.

| To do this | Use this command |
|---|---|
| Remove an app **and its data** | `aesopfenestra uninstall org.example.app` |
| Remove an app and keep its data for a later install | `aesopfenestra uninstall --keep-data org.example.app` |
| Delete an app's data and keep the app | `aesopfenestra clear-data org.example.app` |
| Delete only an app's temporary files | `aesopfenestra clear-cache org.example.app` |

Files that an app saved in the shared storage stay there. You can delete them yourself: see
[Where your files are](#where-your-files-are).

## Choose the window size

```powershell
aesopfenestra launch --size tablet org.example.app
```

| Size | What the app sees |
|---|---|
| `phone` | 420 x 760 (the default) |
| `large` | 480 x 900 |
| `tablet` | 800 x 1280 |
| `fullscreen` | 960 x 540, like a TV, on the full screen |

`--fullscreen` with another size keeps that size, and opens the window on the full screen. Press **F11** in the window to go
to the full screen or back.

If the window is too large for your screen, it opens smaller in the same proportions. When you maximise it, the picture grows
with it.

## Start an app's screensaver

```powershell
aesopfenestra launch --dream org.example.app
```

This works for apps that have an Android screensaver. It fills the screen. Press a key, click or move the mouse to end it.
Some apps use those for their own controls. **Windows key + Backspace** (Back) always ends it.

## Keys

| Key | What it does |
|---|---|
| **F11** | Full screen on or off |
| **Windows key + Backspace** | Back. You can choose another key in the settings |

The shortcut that saves a picture of the app (**Command + S**) is made for macOS.

## Where your files are

Everything is in `%USERPROFILE%\.aesopfenestra\default`:

| Folder or file | What it holds |
|---|---|
| `apps\<package>` | One app and its data |
| `storage` | The shared storage of all apps: `Download`, `Documents`, `DCIM` and so on |
| `storage\Android\data\<package>` | Files that one app saved in the shared storage |
| `fdroid` | F-Droid's list and pictures |
| `config.json` | The settings |

An app sees only the shared storage, never your own Windows folders.

To use another folder, set the environment variable `AESOP_FENESTRA_PREFIX`. For one command, write `--prefix <folder>`
before the command. `--prefix` wins over the variable.

## Settings

The settings are in `config.json`. For example:

```json
{
  "ui_mode": "system",
  "frame_rate": "host",
  "gui_back_button": true,
  "back_shortcut": "ctrl+backspace",
  "display": {
    "width": 420,
    "height": 760
  }
}
```

| Setting | Values | Default |
|---|---|---|
| `ui_mode` | `system`, `light` or `dark`. For now, `system` is the same as `light` | `system` |
| `frame_rate` | `host`, or a number of frames for each second | `host` |
| `gui_back_button` | `true` or `false`: show the back button | `true` |
| `back_shortcut` | A key, alone or with `ctrl`, `alt`, `shift` or `super` (the Windows key). `none` turns it off | `super+backspace` |
| `display` | `width` and `height`, each from 1 to 4096. Together at most 2,097,152 pixels | 420 x 760 |

Give both `width` and `height`. A setting with another name stops the program with an error.
