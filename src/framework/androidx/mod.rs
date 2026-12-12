pub(crate) mod appcompat;
pub(crate) mod fragment;
pub(crate) mod lifecycle;
pub(crate) mod material;
pub(crate) mod preference;
pub(crate) mod recyclerview;

use super::FrameworkClassSpec;

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[
    appcompat::CLASSES,
    fragment::CLASSES,
    lifecycle::CLASSES,
    preference::CLASSES,
    recyclerview::CLASSES,
    material::CLASSES,
];
