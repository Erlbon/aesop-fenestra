use super::FrameworkClassSpec;

pub(crate) mod io;
pub(crate) mod lang;
pub(crate) mod math;
pub(crate) mod net;
pub(crate) mod nio;
pub(crate) mod security;
pub(crate) mod text;
pub(crate) mod time;
pub(crate) mod util;

pub(crate) const ALL_CLASS_GROUPS: &[&'static [FrameworkClassSpec]] = &[
    io::file::CLASSES,
    io::readers_writers::CLASSES,
    io::streams::CLASSES,
    lang::class::CLASSES,
    lang::invoke::CLASSES,
    lang::object::CLASSES,
    lang::primitives::CLASSES,
    lang::generic_types::CLASSES,
    lang::proxy::CLASSES,
    lang::reference::CLASSES,
    lang::reflect::CLASSES,
    lang::string::CLASSES,
    lang::system_math::CLASSES,
    lang::thread::CLASSES,
    lang::thread_local::CLASSES,
    lang::throwable::CLASSES,
    math::CLASSES,
    net::CLASSES,
    net::errors::CLASSES,
    net::inet::CLASSES,
    net::proxy::CLASSES,
    net::socket::CLASSES,
    nio::CLASSES,
    nio::buffer::CLASSES,
    nio::char_buffer::CLASSES,
    nio::charset_coding::CLASSES,
    security::CLASSES,
    security::access_controller::CLASSES,
    security::cert::CLASSES,
    security::cert::factory::CLASSES,
    security::code_signer::CLASSES,
    security::digest_input_stream::CLASSES,
    security::key_store::CLASSES,
    security::secure_random::CLASSES,
    text::break_iterator::CLASSES,
    text::date_format::CLASSES,
    text::normalizer::CLASSES,
    text::number_format::CLASSES,
    time::CLASSES,
    util::arrays_collections::CLASSES,
    util::collections::CLASSES,
    util::concurrent::atomic::CLASSES,
    util::concurrent::blocking_queues::CLASSES,
    util::concurrent::concurrent_linked_queue::CLASSES,
    util::concurrent::executors::CLASSES,
    util::concurrent::locks::CLASSES,
    util::concurrent::synchronizers::CLASSES,
    util::concurrent::time_unit::CLASSES,
    util::date::CLASSES,
    util::jar::CLASSES,
    util::zip::CLASSES,
    util::zip::INFLATER_CLASSES,
    util::map::CLASSES,
    util::misc::CLASSES,
    util::optional::CLASSES,
    util::regex::CLASSES,
    util::service_loader::CLASSES,
    util::stream::CLASSES,
    util::time_zone::CLASSES,
];
