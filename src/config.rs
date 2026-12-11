use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::error::{Result, WinedroidError};
use crate::prefix::WinedroidPrefix;

const DEFAULT_CONFIG_JSON: &str = "{\n  \"ui_mode\": \"system\",\n  \"frame_rate\": \"host\",\n  \"display\": {\n    \"width\": 420,\n    \"height\": 760\n  },\n  \"gui_back_button\": true,\n  \"back_shortcut\": \"cmd+backspace\"\n}\n";

const UI_MODE_TYPE_NORMAL: i32 = 0x01;
const UI_MODE_NIGHT_NO: i32 = 0x10;
const UI_MODE_NIGHT_YES: i32 = 0x20;
const DEFAULT_DISPLAY_WIDTH: u32 = 420;
const DEFAULT_DISPLAY_HEIGHT: u32 = 760;
const TV_DISPLAY_WIDTH: u32 = 960;
const TV_DISPLAY_HEIGHT: u32 = 540;
const MAX_DISPLAY_DIMENSION: u32 = 4096;
const MAX_DISPLAY_PIXELS: u64 = 2_097_152;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplaySize {
    width: u32,
    height: u32,
}

impl DisplaySize {
    pub(crate) fn new(width: u32, height: u32) -> Result<Self> {
        validate_display_dimension("width", width)?;
        validate_display_dimension("height", height)?;

        let pixels = u64::from(width) * u64::from(height);
        if pixels > MAX_DISPLAY_PIXELS {
            return Err(WinedroidError::new(format!(
                "display area must not exceed {MAX_DISPLAY_PIXELS} logical pixels, got {width}x{height} ({pixels} pixels)"
            )));
        }

        Ok(Self { width, height })
    }

    pub(crate) fn preset(name: &str) -> Result<Self> {
        match name {
            "phone" => Self::new(DEFAULT_DISPLAY_WIDTH, DEFAULT_DISPLAY_HEIGHT),
            "large" => Self::new(480, 900),
            "tablet" => Self::new(800, 1280),
            other => Err(WinedroidError::new(format!(
                "unknown window size `{other}`; expected phone, large, tablet or fullscreen"
            ))),
        }
    }

    /// Landscape TV display used by `launch --size fullscreen`: 960x540 at
    /// density 1.0, which is a 1920x1080 TV panel at 2x.
    pub(crate) fn landscape_tv() -> Self {
        Self {
            width: TV_DISPLAY_WIDTH,
            height: TV_DISPLAY_HEIGHT,
        }
    }

    fn parse(value: &Value) -> Result<Self> {
        let Some(object) = value.as_object() else {
            return Err(WinedroidError::new("display must be an object"));
        };

        for key in object.keys() {
            if key != "width" && key != "height" {
                return Err(WinedroidError::new(format!(
                    "unsupported display key `{key}`"
                )));
            }
        }

        let width = parse_display_dimension(object.get("width"), "width")?;
        let height = parse_display_dimension(object.get("height"), "height")?;
        Self::new(width, height)
    }

    pub(crate) fn width(self) -> u32 {
        self.width
    }

    pub(crate) fn height(self) -> u32 {
        self.height
    }

    pub(crate) fn width_i32(self) -> i32 {
        self.width as i32
    }

    pub(crate) fn height_i32(self) -> i32 {
        self.height as i32
    }
}

impl Default for DisplaySize {
    fn default() -> Self {
        Self {
            width: DEFAULT_DISPLAY_WIDTH,
            height: DEFAULT_DISPLAY_HEIGHT,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BackShortcutModifiers {
    pub super_key: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackShortcutKey {
    Backspace,
    Escape,
    Enter,
    Tab,
    Space,
    Delete,
    BracketLeft,
    BracketRight,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    GoBack,
    Letter(char),
    Digit(u8),
    Function(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackShortcutChord {
    pub modifiers: BackShortcutModifiers,
    pub key: BackShortcutKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackShortcut(pub Option<BackShortcutChord>);

impl Default for BackShortcut {
    fn default() -> Self {
        Self(Some(BackShortcutChord {
            modifiers: BackShortcutModifiers {
                super_key: true,
                ctrl: false,
                alt: false,
                shift: false,
            },
            key: BackShortcutKey::Backspace,
        }))
    }
}

impl BackShortcut {
    pub fn parse(value: &Value) -> Result<Self> {
        let Some(raw) = value.as_str() else {
            return Err(WinedroidError::new("back_shortcut must be a string"));
        };
        Self::parse_str(raw)
    }

    pub fn parse_str(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            return Ok(Self(None));
        }

        let mut modifiers = BackShortcutModifiers::default();
        let mut key: Option<BackShortcutKey> = None;

        for part in trimmed.split('+') {
            let token = part.trim().to_ascii_lowercase();
            if token.is_empty() {
                return Err(WinedroidError::new(format!(
                    "back_shortcut `{raw}` contains an empty token"
                )));
            }
            match token.as_str() {
                "cmd" | "command" | "super" | "meta" => modifiers.super_key = true,
                "ctrl" | "control" => modifiers.ctrl = true,
                "alt" | "option" | "opt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                _ => {
                    if key.is_some() {
                        return Err(WinedroidError::new(format!(
                            "back_shortcut `{raw}` specifies more than one key"
                        )));
                    }
                    key = Some(parse_back_shortcut_key(&token, raw)?);
                }
            }
        }

        let Some(key) = key else {
            return Err(WinedroidError::new(format!(
                "back_shortcut `{raw}` must specify a key"
            )));
        };

        Ok(Self(Some(BackShortcutChord { modifiers, key })))
    }
}

fn parse_back_shortcut_key(token: &str, raw: &str) -> Result<BackShortcutKey> {
    match token {
        "backspace" | "bksp" => Ok(BackShortcutKey::Backspace),
        "escape" | "esc" => Ok(BackShortcutKey::Escape),
        "enter" | "return" => Ok(BackShortcutKey::Enter),
        "tab" => Ok(BackShortcutKey::Tab),
        "space" => Ok(BackShortcutKey::Space),
        "delete" | "del" => Ok(BackShortcutKey::Delete),
        "[" | "bracketleft" => Ok(BackShortcutKey::BracketLeft),
        "]" | "bracketright" => Ok(BackShortcutKey::BracketRight),
        "left" | "arrowleft" => Ok(BackShortcutKey::ArrowLeft),
        "right" | "arrowright" => Ok(BackShortcutKey::ArrowRight),
        "up" | "arrowup" => Ok(BackShortcutKey::ArrowUp),
        "down" | "arrowdown" => Ok(BackShortcutKey::ArrowDown),
        "home" => Ok(BackShortcutKey::Home),
        "end" => Ok(BackShortcutKey::End),
        "pageup" => Ok(BackShortcutKey::PageUp),
        "pagedown" => Ok(BackShortcutKey::PageDown),
        "goback" | "browserback" | "back" => Ok(BackShortcutKey::GoBack),
        _ => {
            if let Some(rest) = token.strip_prefix('f') {
                if let Ok(number) = rest.parse::<u8>() {
                    if (1..=12).contains(&number) {
                        return Ok(BackShortcutKey::Function(number));
                    }
                }
            }
            let mut chars = token.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                if ch.is_ascii_alphabetic() {
                    return Ok(BackShortcutKey::Letter(ch.to_ascii_lowercase()));
                }
                if let Some(digit) = ch.to_digit(10) {
                    return Ok(BackShortcutKey::Digit(digit as u8));
                }
            }
            Err(WinedroidError::new(format!(
                "unsupported back_shortcut key `{token}` in `{raw}`"
            )))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WinedroidConfig {
    ui_mode: WinedroidUiMode,
    frame_rate: WinedroidFrameRate,
    display_size: DisplaySize,
    gui_back_button: bool,
    back_shortcut: BackShortcut,
}

impl Default for WinedroidConfig {
    fn default() -> Self {
        Self {
            ui_mode: WinedroidUiMode::System,
            frame_rate: WinedroidFrameRate::Host,
            display_size: DisplaySize::default(),
            gui_back_button: true,
            back_shortcut: BackShortcut::default(),
        }
    }
}

impl WinedroidConfig {
    pub(crate) fn load_or_create(prefix: &WinedroidPrefix) -> Result<Self> {
        let path = prefix.config_path();

        if !path.exists() {
            create_default_config(prefix.root(), &path)?;
            return Ok(Self::default());
        }

        let contents = fs::read_to_string(&path).map_err(|error| {
            WinedroidError::with_source(
                format!("failed to read Winedroid config `{}`", path.display()),
                error,
            )
        })?;

        Self::parse(&contents).map_err(|error| {
            WinedroidError::new(format!(
                "failed to parse Winedroid config `{}`\n{error}",
                path.display()
            ))
        })
    }

    #[cfg(test)]
    pub(crate) fn with_ui_mode(ui_mode: WinedroidUiMode) -> Self {
        Self {
            ui_mode,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn with_frame_rate(frame_rate: WinedroidFrameRate) -> Self {
        Self {
            frame_rate,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn with_display_size(width: u32, height: u32) -> Self {
        Self {
            display_size: DisplaySize::new(width, height)
                .expect("test display size should be valid"),
            ..Self::default()
        }
    }

    pub(crate) fn override_display_size(mut self, display_size: DisplaySize) -> Self {
        self.display_size = display_size;
        self
    }

    pub(crate) fn android_configuration_ui_mode(&self) -> i32 {
        self.ui_mode.android_configuration_ui_mode()
    }

    pub(crate) fn frame_rate(&self) -> WinedroidFrameRate {
        self.frame_rate
    }

    pub(crate) fn display_size(&self) -> DisplaySize {
        self.display_size
    }

    pub(crate) fn gui_back_button(&self) -> bool {
        self.gui_back_button
    }

    pub(crate) fn back_shortcut(&self) -> BackShortcut {
        self.back_shortcut
    }

    fn parse(contents: &str) -> Result<Self> {
        let value: Value = serde_json::from_str(contents)
            .map_err(|error| WinedroidError::with_source("config is not valid JSON", error))?;
        let Some(object) = value.as_object() else {
            return Err(WinedroidError::new("config root must be a JSON object"));
        };

        for key in object.keys() {
            if key != "ui_mode"
                && key != "frame_rate"
                && key != "display"
                && key != "gui_back_button"
                && key != "back_shortcut"
            {
                return Err(WinedroidError::new(format!(
                    "unsupported config key `{key}`"
                )));
            }
        }

        let ui_mode = match object.get("ui_mode") {
            Some(value) => WinedroidUiMode::parse(value)?,
            None => WinedroidUiMode::System,
        };

        let frame_rate = match object.get("frame_rate") {
            Some(value) => WinedroidFrameRate::parse(value)?,
            None => WinedroidFrameRate::Host,
        };

        let display_size = match object.get("display") {
            Some(value) => DisplaySize::parse(value)?,
            None => DisplaySize::default(),
        };

        let gui_back_button = match object.get("gui_back_button") {
            Some(Value::Bool(enabled)) => *enabled,
            Some(_) => {
                return Err(WinedroidError::new(
                    "gui_back_button must be a boolean (`true` or `false`)",
                ));
            }
            None => true,
        };

        let back_shortcut = match object.get("back_shortcut") {
            Some(value) => BackShortcut::parse(value)?,
            None => BackShortcut::default(),
        };

        Ok(Self {
            ui_mode,
            frame_rate,
            display_size,
            gui_back_button,
            back_shortcut,
        })
    }
}

fn parse_display_dimension(value: Option<&Value>, name: &str) -> Result<u32> {
    let Some(value) = value else {
        return Err(WinedroidError::new(format!(
            "display.{name} is required when display is configured"
        )));
    };
    let Some(value) = value.as_u64() else {
        return Err(WinedroidError::new(format!(
            "display.{name} must be an integer from 1 through {MAX_DISPLAY_DIMENSION}"
        )));
    };
    if value == 0 || value > u64::from(MAX_DISPLAY_DIMENSION) {
        return Err(WinedroidError::new(format!(
            "display.{name} must be an integer from 1 through {MAX_DISPLAY_DIMENSION}, got {value}"
        )));
    }

    Ok(value as u32)
}

fn validate_display_dimension(name: &str, value: u32) -> Result<()> {
    if value == 0 || value > MAX_DISPLAY_DIMENSION {
        return Err(WinedroidError::new(format!(
            "display.{name} must be an integer from 1 through {MAX_DISPLAY_DIMENSION}, got {value}"
        )));
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WinedroidUiMode {
    System,
    Light,
    Dark,
}

impl WinedroidUiMode {
    fn parse(value: &Value) -> Result<Self> {
        let Some(value) = value.as_str() else {
            return Err(WinedroidError::new("ui_mode must be a string"));
        };

        match value {
            "system" => Ok(Self::System),
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            _ => Err(WinedroidError::new(format!(
                "ui_mode must be `system`, `light`, or `dark`, got `{value}`"
            ))),
        }
    }

    fn android_configuration_ui_mode(self) -> i32 {
        match self {
            // cite: frameworks-base UiModeManagerService.java#updateConfigurationLocked
            Self::System => UI_MODE_TYPE_NORMAL | UI_MODE_NIGHT_NO,
            Self::Light => UI_MODE_TYPE_NORMAL | UI_MODE_NIGHT_NO,
            Self::Dark => UI_MODE_TYPE_NORMAL | UI_MODE_NIGHT_YES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WinedroidFrameRate {
    Host,
    Fixed { frames_per_second: u32 },
}

impl WinedroidFrameRate {
    fn parse(value: &Value) -> Result<Self> {
        if let Some(text) = value.as_str() {
            return match text {
                "host" => Ok(Self::Host),
                _ => Err(WinedroidError::new(format!(
                    "frame_rate string must be `host`, got `{text}`"
                ))),
            };
        }

        if let Some(number) = value.as_u64() {
            if number == 0 || number > u64::from(u32::MAX) {
                return Err(WinedroidError::new(format!(
                    "frame_rate must be a positive frames-per-second value, got `{number}`"
                )));
            }
            return Ok(Self::Fixed {
                frames_per_second: number as u32,
            });
        }

        Err(WinedroidError::new(
            "frame_rate must be the string `host` or a positive integer frames-per-second value",
        ))
    }
}

fn create_default_config(prefix_root: &Path, path: &Path) -> Result<()> {
    fs::create_dir_all(prefix_root).map_err(|error| {
        WinedroidError::with_source(
            format!(
                "failed to create Winedroid prefix `{}`",
                prefix_root.display()
            ),
            error,
        )
    })?;
    fs::write(path, DEFAULT_CONFIG_JSON).map_err(|error| {
        WinedroidError::with_source(
            format!(
                "failed to write default Winedroid config `{}`",
                path.display()
            ),
            error,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn missing_config_file_is_created_with_default_runtime_settings() {
        let root = unique_test_dir("missing");
        let prefix = WinedroidPrefix::from_root(root.clone());

        let config = WinedroidConfig::load_or_create(&prefix).expect("config should load");

        assert_eq!(config, WinedroidConfig::default());
        assert_eq!(
            config.android_configuration_ui_mode(),
            UI_MODE_TYPE_NORMAL | UI_MODE_NIGHT_NO
        );
        assert_eq!(config.display_size(), DisplaySize::default());
        assert_eq!(
            fs::read_to_string(prefix.config_path()).expect("default config should exist"),
            DEFAULT_CONFIG_JSON
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn parses_light_and_dark_ui_modes() {
        let light =
            WinedroidConfig::parse("{\"ui_mode\":\"light\"}").expect("light config should parse");
        let dark =
            WinedroidConfig::parse("{\"ui_mode\":\"dark\"}").expect("dark config should parse");

        assert_eq!(light.android_configuration_ui_mode(), 0x11);
        assert_eq!(dark.android_configuration_ui_mode(), 0x21);
    }

    #[test]
    fn rejects_unknown_config_keys() {
        let error = WinedroidConfig::parse("{\"ui_mode\":\"dark\",\"package\":\"x\"}")
            .expect_err("unknown key should fail");

        assert!(
            error.to_string().contains("unsupported config key"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn frame_rate_defaults_to_host_when_absent() {
        let config =
            WinedroidConfig::parse("{\"ui_mode\":\"system\"}").expect("config should parse");

        assert_eq!(config.frame_rate(), WinedroidFrameRate::Host);
    }

    #[test]
    fn display_size_defaults_when_absent_and_parses_atomic_custom_size() {
        let default =
            WinedroidConfig::parse("{\"ui_mode\":\"system\"}").expect("legacy config should parse");
        let custom = WinedroidConfig::parse("{\"display\":{\"width\":420,\"height\":910}}")
            .expect("custom display should parse");

        assert_eq!(default.display_size(), DisplaySize::default());
        assert_eq!(custom.display_size(), DisplaySize::new(420, 910).unwrap());
    }

    #[test]
    fn display_size_rejects_partial_wrong_type_zero_unknown_and_excessive_area() {
        for invalid in [
            "{\"display\":null}",
            "{\"display\":{\"width\":420}}",
            "{\"display\":{\"height\":910}}",
            "{\"display\":{\"width\":420,\"height\":\"910\"}}",
            "{\"display\":{\"width\":420.0,\"height\":910}}",
            "{\"display\":{\"width\":420.5,\"height\":910}}",
            "{\"display\":{\"width\":-420,\"height\":910}}",
            "{\"display\":{\"width\":true,\"height\":910}}",
            "{\"display\":{\"width\":0,\"height\":910}}",
            "{\"display\":{\"width\":4097,\"height\":1}}",
            "{\"display\":{\"width\":420,\"height\":910,\"density\":1}}",
            "{\"display\":{\"width\":2048,\"height\":2048}}",
        ] {
            let error = WinedroidConfig::parse(invalid)
                .expect_err(&format!("display config `{invalid}` should be rejected"));
            assert!(
                error.to_string().contains("display"),
                "unexpected error for `{invalid}`: {error}"
            );
        }
    }

    #[test]
    fn display_size_accepts_dimension_and_area_boundaries() {
        assert_eq!(
            DisplaySize::new(4096, 512).expect("maximum display area should be valid"),
            DisplaySize {
                width: 4096,
                height: 512,
            }
        );
        assert!(DisplaySize::new(4096, 513).is_err());
        assert!(DisplaySize::new(1, 4096).is_ok());
    }

    #[test]
    fn parses_host_and_fixed_frame_rates() {
        let host = WinedroidConfig::parse("{\"frame_rate\":\"host\"}")
            .expect("host frame_rate should parse");
        let fixed =
            WinedroidConfig::parse("{\"frame_rate\":120}").expect("fixed frame_rate should parse");

        assert_eq!(host.frame_rate(), WinedroidFrameRate::Host);
        assert_eq!(
            fixed.frame_rate(),
            WinedroidFrameRate::Fixed {
                frames_per_second: 120
            }
        );
    }

    #[test]
    fn rejects_invalid_frame_rates() {
        for invalid in [
            "{\"frame_rate\":0}",
            "{\"frame_rate\":-1}",
            "{\"frame_rate\":59.5}",
            "{\"frame_rate\":\"fast\"}",
            "{\"frame_rate\":true}",
        ] {
            let error = WinedroidConfig::parse(invalid)
                .expect_err(&format!("frame_rate `{invalid}` should be rejected"));
            assert!(
                error.to_string().contains("frame_rate"),
                "unexpected error for `{invalid}`: {error}"
            );
        }
    }

    #[test]
    fn parses_gui_back_button_and_back_shortcut_defaults_and_overrides() {
        let default = WinedroidConfig::parse("{}").expect("empty config should parse");
        assert!(default.gui_back_button());
        assert_eq!(default.back_shortcut(), BackShortcut::default());

        let disabled =
            WinedroidConfig::parse("{\"gui_back_button\":false,\"back_shortcut\":\"none\"}")
                .expect("disabled back config should parse");
        assert!(!disabled.gui_back_button());
        assert_eq!(disabled.back_shortcut(), BackShortcut(None));

        let escape = WinedroidConfig::parse("{\"back_shortcut\":\"escape\"}")
            .expect("escape shortcut should parse");
        assert_eq!(
            escape.back_shortcut(),
            BackShortcut(Some(BackShortcutChord {
                modifiers: BackShortcutModifiers::default(),
                key: BackShortcutKey::Escape,
            }))
        );

        let bracket = WinedroidConfig::parse("{\"back_shortcut\":\"cmd+[\"}")
            .expect("cmd+[ shortcut should parse");
        assert_eq!(
            bracket.back_shortcut(),
            BackShortcut(Some(BackShortcutChord {
                modifiers: BackShortcutModifiers {
                    super_key: true,
                    ..BackShortcutModifiers::default()
                },
                key: BackShortcutKey::BracketLeft,
            }))
        );

        let alt_left = WinedroidConfig::parse("{\"back_shortcut\":\"Alt + Left\"}")
            .expect("alt+left shortcut should parse");
        assert_eq!(
            alt_left.back_shortcut(),
            BackShortcut(Some(BackShortcutChord {
                modifiers: BackShortcutModifiers {
                    alt: true,
                    ..BackShortcutModifiers::default()
                },
                key: BackShortcutKey::ArrowLeft,
            }))
        );
    }

    #[test]
    fn rejects_invalid_gui_back_button_and_back_shortcut() {
        for invalid in [
            "{\"gui_back_button\":\"yes\"}",
            "{\"gui_back_button\":1}",
            "{\"back_shortcut\":true}",
            "{\"back_shortcut\":\"cmd+\"}",
            "{\"back_shortcut\":\"cmd+ctrl\"}",
            "{\"back_shortcut\":\"cmd+a+b\"}",
            "{\"back_shortcut\":\"cmd+unknownkey\"}",
        ] {
            assert!(
                WinedroidConfig::parse(invalid).is_err(),
                "config `{invalid}` should be rejected"
            );
        }
    }

    fn unique_test_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("test clock should be after unix epoch")
            .as_nanos();

        std::env::temp_dir().join(format!(
            "winedroid-config-test-{name}-{}-{nanos}",
            std::process::id()
        ))
    }
}
