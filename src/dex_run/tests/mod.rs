mod dex_builder;
mod helpers;
mod missing_support;

use std::path::{Path, PathBuf};

mod activity_window;
mod android_animation;
mod android_app_job;
mod android_content_resources;
mod android_content_storage;
mod android_context_services;
mod android_dream_service;
mod android_graphics;
mod android_layout_menu;
#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
mod android_media_codec;
mod android_net_connectivity;
mod android_os_binder;
mod android_os_handler;
mod android_platform_misc;
mod android_text_image;
mod android_view_core;
mod android_widget_adapters;
mod androidx_lifecycle_work;
mod androidx_runtime_widget;
mod bootstrap_fields;
mod class_new_instance_contract;
mod collector;
mod content_storage_smoke;
mod coroutine_contract;
mod gles2_nio_contract;
mod input;
mod java_box_locale;
mod java_concurrency_atomic;
mod java_core_fdroid_primitives;
mod java_core_runtime;
mod java_io;
mod java_json_collection_extra;
mod java_library_border;
mod java_lists;
mod java_maps;
mod java_math_util;
mod java_net_http;
mod java_net_sockets;
mod java_net_tls;
mod java_nio_char_buffer;
mod java_reflection;
mod java_reflection_generics;
mod java_reflection_methods;
mod java_reflection_proxy;
mod java_regex_util;
mod java_sets_collections;
mod java_streams;
mod java_string_text;
mod java_xml;
#[cfg(all(windows, target_arch = "x86_64"))]
mod native_library;
mod runtime_core;
mod sqlite_security;
mod static_bootstrap;
mod third_party_runtime;

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[test]
fn aot_cache_dir_derives_from_explicit_runtime_dir_without_filename_guessing() {
    assert_eq!(
        super::aot_cache_dir(
            Some(Path::new("/tmp/aesopfenestra/apps/com.example/runtime")),
            None,
        ),
        Some(PathBuf::from("/tmp/aesopfenestra/apps/com.example/oat"))
    );
    assert_eq!(
        super::aot_cache_dir(
            None,
            Some(Path::new("/tmp/aesopfenestra/apps/com.example/data")),
        ),
        Some(PathBuf::from("/tmp/aesopfenestra/apps/com.example/oat"))
    );
    assert_eq!(super::aot_cache_dir(None, None), None);
}
