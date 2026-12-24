use super::FrameworkClassSpec;

pub(crate) mod expat;
pub(crate) mod json;

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[json::CLASSES];
