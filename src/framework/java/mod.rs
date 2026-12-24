use super::FrameworkClassSpec;

pub(crate) mod io;
pub(crate) mod lang;
pub(crate) mod net;
pub(crate) mod nio;
pub(crate) mod security;
pub(crate) mod text;
pub(crate) mod util;

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[
    io::nio_path::CLASSES,
    io::io_bridge::CLASSES,
    io::streams::CLASSES,
    lang::class::CLASSES,
    lang::invoke::CLASSES,
    lang::object::CLASSES,
    lang::primitives::CLASSES,
    lang::generic_types::CLASSES,
    lang::process::CLASSES,
    lang::proxy::CLASSES,
    lang::reference::CLASSES,
    lang::reflect::CLASSES,
    lang::string::CLASSES,
    lang::system_math::CLASSES,
    lang::thread::CLASSES,
    lang::thread_local::CLASSES,
    lang::throwable::CLASSES,
    net::CLASSES,
    net::errors::CLASSES,
    net::inet::CLASSES,
    net::socket::CLASSES,
    net::socket_io::CLASSES,
    nio::CLASSES,
    nio::buffer::CLASSES,
    nio::char_buffer::CLASSES,
    nio::charset_coding::CLASSES,
    security::CLASSES,
    security::cert::CLASSES,
    security::cert::factory::CLASSES,
    security::code_signer::CLASSES,
    security::key_store::CLASSES,
    security::secure_random::CLASSES,
    text::break_iterator::CLASSES,
    text::normalizer::CLASSES,
    util::concurrent::locks::CLASSES,
    util::jar::CLASSES,
    util::misc::BUILDER_CLASSES,
    util::misc::CLASSES,
    util::regex::CLASSES,
    util::service_loader::CLASSES,
    util::time_zone::CLASSES,
];
