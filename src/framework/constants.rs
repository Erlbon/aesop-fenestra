pub(crate) const MAX_INVOCATION_DEPTH: usize = 4096;
pub(crate) const DEX_ACC_STATIC: u32 = 0x0008;
// cite: art modifiers.h#kAccFinal
pub(crate) const DEX_ACC_FINAL: u32 = 0x0010;
pub(crate) const DEX_ACC_VOLATILE: u32 = 0x0040;
pub(crate) const JAVA_ACC_PUBLIC: u32 = 0x0001;
pub(crate) const JAVA_ACC_PRIVATE: u32 = 0x0002;
#[cfg(test)]
pub(crate) const JAVA_ACC_PROTECTED: u32 = 0x0004;
pub(crate) const JAVA_ACC_FINAL: u32 = 0x0010;
#[cfg(test)]
pub(crate) const JAVA_ACC_TRANSIENT: u32 = 0x0080;
pub(crate) const JAVA_ACC_INTERFACE: u32 = 0x0200;
pub(crate) const JAVA_ACC_ABSTRACT: u32 = 0x0400;
pub(crate) const JAVA_ACC_SYNTHETIC: u32 = 0x1000;
#[cfg(test)]
pub(crate) const ANDROID_CALENDAR_HOUR_OF_DAY: i32 = 11;
pub(crate) const BOOTSTRAP_ANDROID_SDK_INT: i32 = 35;
pub(crate) const ANDROID_PERMISSION_GRANTED: i32 = 0;
pub(crate) const ANDROID_PERMISSION_DENIED: i32 = -1;
pub(crate) const BOOTSTRAP_PROCESS_NAME: &str = "aesopfenestra.bootstrap";
pub(crate) const BOOTSTRAP_PROCESS_ID: i32 = 1000;
pub(crate) const BOOTSTRAP_PROCESS_UID: i32 = 10000;
#[cfg(test)]
pub(crate) const BOOTSTRAP_DISPLAY_WIDTH: i32 = 420;
#[cfg(test)]
pub(crate) const BOOTSTRAP_DISPLAY_HEIGHT: i32 = 760;
#[cfg(test)]
pub(crate) const BOOTSTRAP_DISPLAY_DENSITY: f32 = 1.0;
pub(crate) const BOOTSTRAP_DISPLAY_DENSITY_DPI: i32 = 160;
pub(crate) const BOOTSTRAP_FONT_SCALE: f32 = 1.0;
pub(crate) const ANDROID_CONTENT_VIEW_ID: i32 = 16908290;
// cite: frameworks-base screen_toolbar.xml#action_bar
pub(crate) const ANDROID_ACTION_BAR_VIEW_ID: i32 = 0x01ff_0001;
pub(crate) const XML_PULL_START_DOCUMENT: i32 = 0;
pub(crate) const XML_PULL_END_DOCUMENT: i32 = 1;
pub(crate) const XML_PULL_START_TAG: i32 = 2;
pub(crate) const XML_PULL_END_TAG: i32 = 3;
pub(crate) const ANDROID_INTENT_ACTION_VIEW: &str = "android.intent.action.VIEW";
pub(crate) const MAX_UI_THREAD_PUMP_PASSES: usize = 8;
pub(crate) const FRAME_INTERVAL_NANOS: i64 = 16_666_666;
