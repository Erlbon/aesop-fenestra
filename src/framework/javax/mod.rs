pub(crate) mod microedition;
pub(crate) mod net;

use super::FrameworkClassSpec;

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[
    microedition::khronos::egl::CLASSES,
    microedition::khronos::opengles::CLASSES,
    net::CLASSES,
    net::ssl::CLASSES,
    net::ssl::context::CLASSES,
    net::ssl::parameters::CLASSES,
    net::ssl::session::CLASSES,
    net::ssl::socket::CLASSES,
    net::ssl::trust::CLASSES,
];
