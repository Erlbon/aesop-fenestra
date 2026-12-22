use std::rc::Rc;

use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const LRU_CACHE: &str = "Landroid/util/LruCache;";
const LINKED_HASH_MAP: &str = "Ljava/util/LinkedHashMap;";
const OBJECT: &str = "Ljava/lang/Object;";

type Flow<T> = std::result::Result<T, DexExecutionResult>;

macro_rules! guest {
    ($expression:expr) => {
        match $expression? {
            Ok(value) => value,
            Err(thrown) => return Ok(Err(thrown)),
        }
    };
}

macro_rules! export {
    ($expression:expr) => {
        match $expression? {
            Ok(value) => value,
            Err(thrown) => return Ok(Some(thrown)),
        }
    };
}

// cite: frameworks-base LruCache.java#LruCache, get, put, remove, trimToSize, resize, evictAll, entryRemoved, create, sizeOf, size, maxSize, hitCount, missCount, createCount, putCount, evictionCount, snapshot, toString
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: LRU_CACHE,
    superclass: Some(OBJECT),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(I)V",
            handler: init,
        },
        MethodSpec {
            name: "get",
            proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
            handler: get,
        },
        MethodSpec {
            name: "put",
            proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            handler: put,
        },
        MethodSpec {
            name: "remove",
            proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
            handler: remove,
        },
        MethodSpec {
            name: "trimToSize",
            proto: "(I)V",
            handler: trim_to_size,
        },
        MethodSpec {
            name: "resize",
            proto: "(I)V",
            handler: resize,
        },
        MethodSpec {
            name: "evictAll",
            proto: "()V",
            handler: evict_all,
        },
        MethodSpec {
            name: "entryRemoved",
            proto: "(ZLjava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)V",
            handler: entry_removed,
        },
        MethodSpec {
            name: "create",
            proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
            handler: create,
        },
        MethodSpec {
            name: "sizeOf",
            proto: "(Ljava/lang/Object;Ljava/lang/Object;)I",
            handler: size_of,
        },
        MethodSpec {
            name: "size",
            proto: "()I",
            handler: counter_size,
        },
        MethodSpec {
            name: "maxSize",
            proto: "()I",
            handler: counter_max_size,
        },
        MethodSpec {
            name: "hitCount",
            proto: "()I",
            handler: counter_hit_count,
        },
        MethodSpec {
            name: "missCount",
            proto: "()I",
            handler: counter_miss_count,
        },
        MethodSpec {
            name: "createCount",
            proto: "()I",
            handler: counter_create_count,
        },
        MethodSpec {
            name: "putCount",
            proto: "()I",
            handler: counter_put_count,
        },
        MethodSpec {
            name: "evictionCount",
            proto: "()I",
            handler: counter_eviction_count,
        },
        MethodSpec {
            name: "snapshot",
            proto: "()Ljava/util/Map;",
            handler: snapshot,
        },
        MethodSpec {
            name: "toString",
            proto: "()Ljava/lang/String;",
            handler: to_string,
        },
    ],
}];

fn field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: LRU_CACHE.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

fn counter(call: &FrameworkCall<'_>, this: &DexValue, name: &str) -> i32 {
    match call.read_field(this, &field(name, "I")) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    }
}

fn set_counter(call: &FrameworkCall<'_>, this: &DexValue, name: &str, value: i32) {
    call.write_field(this, &field(name, "I"), DexValue::Int(value));
}

fn add_counter(call: &FrameworkCall<'_>, this: &DexValue, name: &str, delta: i32) {
    set_counter(call, this, name, counter(call, this, name) + delta);
}

fn throw(call: &FrameworkCall<'_>, class_descriptor: &str, message: &str) -> DexExecutionResult {
    DexExecutionResult::Throw(
        call.vm()
            .allocate_generated_exception(DexGeneratedException {
                class_descriptor: class_descriptor.to_owned(),
                detail_message: Some(message.to_owned()),
            }),
    )
}

fn proto(shorty: &str, return_type: &str, parameters: &[&str]) -> DexProto {
    DexProto {
        shorty: shorty.to_owned(),
        return_type: return_type.to_owned(),
        parameters: parameters.iter().map(|value| (*value).to_owned()).collect(),
    }
}

fn invoke(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    name: &str,
    proto: DexProto,
    arguments: Vec<DexValue>,
) -> Result<Flow<DexValue>> {
    let result = call.vm().dispatch_object_method(
        receiver,
        name,
        proto,
        arguments,
        "LruCache",
        call.depth(),
    )?;
    Ok(match result {
        DexExecutionResult::Throw(exception) => Err(DexExecutionResult::Throw(exception)),
        DexExecutionResult::Value(value) => Ok(value),
        DexExecutionResult::Int(value) => Ok(DexValue::Int(value)),
        _ => Ok(DexValue::Null),
    })
}

fn map_of(call: &FrameworkCall<'_>, this: &DexValue) -> Option<DexValue> {
    call.read_field(this, &field("map", "Ljava/util/LinkedHashMap;"))
}

fn map_get(call: &FrameworkCall<'_>, map: &DexValue, key: &DexValue) -> Result<Flow<DexValue>> {
    invoke(
        call,
        map,
        "get",
        proto("LL", OBJECT, &[OBJECT]),
        vec![key.clone()],
    )
}

fn map_remove(call: &FrameworkCall<'_>, map: &DexValue, key: &DexValue) -> Result<Flow<DexValue>> {
    invoke(
        call,
        map,
        "remove",
        proto("LL", OBJECT, &[OBJECT]),
        vec![key.clone()],
    )
}

// cite: libcore LinkedHashMap.java#get, put, afterNodeAccess
fn map_put_accessed(
    call: &FrameworkCall<'_>,
    map: &DexValue,
    key: &DexValue,
    value: &DexValue,
) -> Result<Flow<DexValue>> {
    let previous = guest!(map_remove(call, map, key));
    guest!(invoke(
        call,
        map,
        "put",
        proto("LLL", OBJECT, &[OBJECT, OBJECT]),
        vec![key.clone(), value.clone()],
    ));
    Ok(Ok(previous))
}

// cite: libcore LinkedHashMap.java#get, afterNodeAccess
fn map_get_accessed(
    call: &FrameworkCall<'_>,
    map: &DexValue,
    key: &DexValue,
) -> Result<Flow<DexValue>> {
    let value = guest!(map_get(call, map, key));
    if !is_null(&value) {
        guest!(map_put_accessed(call, map, key, &value));
    }
    Ok(Ok(value))
}

// cite: frameworks-base LruCache.java#safeSizeOf
fn safe_size_of(
    call: &FrameworkCall<'_>,
    this: &DexValue,
    key: &DexValue,
    value: &DexValue,
) -> Result<Flow<i32>> {
    let result = guest!(invoke(
        call,
        this,
        "sizeOf",
        proto("ILL", "I", &[OBJECT, OBJECT]),
        vec![key.clone(), value.clone()],
    ));
    match result {
        DexValue::Int(size) if size >= 0 => Ok(Ok(size)),
        _ => Ok(Err(throw(
            call,
            "Ljava/lang/IllegalStateException;",
            "Negative size",
        ))),
    }
}

fn entry_removed_call(
    call: &FrameworkCall<'_>,
    this: &DexValue,
    evicted: bool,
    key: &DexValue,
    old_value: &DexValue,
    new_value: &DexValue,
) -> Result<Flow<()>> {
    guest!(invoke(
        call,
        this,
        "entryRemoved",
        proto("VZLLL", "V", &["Z", OBJECT, OBJECT, OBJECT]),
        vec![
            DexValue::Int(i32::from(evicted)),
            key.clone(),
            old_value.clone(),
            new_value.clone(),
        ],
    ));
    Ok(Ok(()))
}

fn class_name(this: &DexValue) -> String {
    let descriptor = match this {
        DexValue::Object(object) => object.class_descriptor.to_string(),
        DexValue::Reference(reference) => {
            reference.split(':').next().unwrap_or_default().to_owned()
        }
        _ => LRU_CACHE.to_owned(),
    };
    descriptor
        .trim_start_matches('L')
        .trim_end_matches(';')
        .replace('/', ".")
}

// cite: frameworks-base LruCache.java#trimToSize
fn trim(call: &FrameworkCall<'_>, this: &DexValue, max_size: i32) -> Result<Flow<()>> {
    let Some(map) = map_of(call, this) else {
        return Ok(Ok(()));
    };
    loop {
        let size = counter(call, this, "size");
        let entries = call.vm().map_entry_snapshot(&map);
        if size < 0 || (entries.is_empty() && size != 0) {
            return Ok(Err(throw(
                call,
                "Ljava/lang/IllegalStateException;",
                &format!(
                    "{}.sizeOf() is reporting inconsistent results!",
                    class_name(this)
                ),
            )));
        }
        if size <= max_size {
            return Ok(Ok(()));
        }
        let Some((key, value)) = entries.into_iter().next() else {
            return Ok(Ok(()));
        };
        guest!(map_remove(call, &map, &key));
        let removed_size = guest!(safe_size_of(call, this, &key, &value));
        set_counter(call, this, "size", size - removed_size);
        add_counter(call, this, "evictionCount", 1);
        guest!(entry_removed_call(
            call,
            this,
            true,
            &key,
            &value,
            &DexValue::Null
        ));
    }
}

// cite: frameworks-base LruCache.java#LruCache
fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(this), Some(DexValue::Int(max_size))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if *max_size <= 0 {
        return Ok(Some(throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "maxSize <= 0",
        )));
    }
    set_counter(call, this, "maxSize", *max_size);
    call.write_field(
        this,
        &field("map", "Ljava/util/LinkedHashMap;"),
        call.alloc_object(LINKED_HASH_MAP),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base LruCache.java#get
fn get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(this), Some(key)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(map) = map_of(call, this) else {
        return Ok(None);
    };
    if is_null(key) {
        return Ok(Some(throw(
            call,
            "Ljava/lang/NullPointerException;",
            "key == null",
        )));
    }
    let map_value = export!(map_get_accessed(call, &map, key));
    if !is_null(&map_value) {
        add_counter(call, this, "hitCount", 1);
        return Ok(Some(DexExecutionResult::Value(map_value)));
    }
    add_counter(call, this, "missCount", 1);
    let created = export!(invoke(
        call,
        this,
        "create",
        proto("LL", OBJECT, &[OBJECT]),
        vec![key.clone()],
    ));
    if is_null(&created) {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    add_counter(call, this, "createCount", 1);
    let previous = export!(map_put_accessed(call, &map, key, &created));
    if !is_null(&previous) {
        export!(map_put_accessed(call, &map, key, &previous));
        export!(entry_removed_call(
            call, this, false, key, &created, &previous
        ));
        return Ok(Some(DexExecutionResult::Value(previous)));
    }
    let added = export!(safe_size_of(call, this, key, &created));
    add_counter(call, this, "size", added);
    export!(trim(call, this, counter(call, this, "maxSize")));
    Ok(Some(DexExecutionResult::Value(created)))
}

// cite: frameworks-base LruCache.java#put
fn put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(this), Some(key), Some(value)) = (call.arg(0), call.arg(1), call.arg(2)) else {
        return Ok(None);
    };
    let Some(map) = map_of(call, this) else {
        return Ok(None);
    };
    if is_null(key) || is_null(value) {
        return Ok(Some(throw(
            call,
            "Ljava/lang/NullPointerException;",
            "key == null || value == null",
        )));
    }
    add_counter(call, this, "putCount", 1);
    let added = export!(safe_size_of(call, this, key, value));
    add_counter(call, this, "size", added);
    let previous = export!(map_put_accessed(call, &map, key, value));
    if !is_null(&previous) {
        let replaced = export!(safe_size_of(call, this, key, &previous));
        add_counter(call, this, "size", -replaced);
        export!(entry_removed_call(call, this, false, key, &previous, value));
    }
    export!(trim(call, this, counter(call, this, "maxSize")));
    Ok(Some(DexExecutionResult::Value(previous)))
}

// cite: frameworks-base LruCache.java#remove
fn remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(this), Some(key)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(map) = map_of(call, this) else {
        return Ok(None);
    };
    if is_null(key) {
        return Ok(Some(throw(
            call,
            "Ljava/lang/NullPointerException;",
            "key == null",
        )));
    }
    let previous = export!(map_remove(call, &map, key));
    if !is_null(&previous) {
        let removed = export!(safe_size_of(call, this, key, &previous));
        add_counter(call, this, "size", -removed);
        export!(entry_removed_call(
            call,
            this,
            false,
            key,
            &previous,
            &DexValue::Null
        ));
    }
    Ok(Some(DexExecutionResult::Value(previous)))
}

// cite: frameworks-base LruCache.java#trimToSize
fn trim_to_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(this), Some(DexValue::Int(max_size))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    export!(trim(call, this, *max_size));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base LruCache.java#resize
fn resize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(this), Some(DexValue::Int(max_size))) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if *max_size <= 0 {
        return Ok(Some(throw(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "maxSize <= 0",
        )));
    }
    set_counter(call, this, "maxSize", *max_size);
    export!(trim(call, this, *max_size));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base LruCache.java#evictAll
fn evict_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(this) = call.arg(0) else {
        return Ok(None);
    };
    export!(trim(call, this, -1));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base LruCache.java#entryRemoved
fn entry_removed(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base LruCache.java#create
fn create(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

// cite: frameworks-base LruCache.java#sizeOf
fn size_of(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn counter_value(call: &FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some(this) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(counter(call, this, name))))
}

// cite: frameworks-base LruCache.java#size
fn counter_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "size")
}

// cite: frameworks-base LruCache.java#maxSize
fn counter_max_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "maxSize")
}

// cite: frameworks-base LruCache.java#hitCount
fn counter_hit_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "hitCount")
}

// cite: frameworks-base LruCache.java#missCount
fn counter_miss_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "missCount")
}

// cite: frameworks-base LruCache.java#createCount
fn counter_create_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "createCount")
}

// cite: frameworks-base LruCache.java#putCount
fn counter_put_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "putCount")
}

// cite: frameworks-base LruCache.java#evictionCount
fn counter_eviction_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    counter_value(call, "evictionCount")
}

// cite: frameworks-base LruCache.java#snapshot
fn snapshot(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(this) = call.arg(0) else {
        return Ok(None);
    };
    let Some(map) = map_of(call, this) else {
        return Ok(None);
    };
    let copy = call.alloc_object(LINKED_HASH_MAP);
    export!(invoke(
        call,
        &copy,
        "putAll",
        proto("VL", "V", &["Ljava/util/Map;"]),
        vec![map],
    ));
    Ok(Some(DexExecutionResult::Value(copy)))
}

// cite: frameworks-base LruCache.java#toString
fn to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(this) = call.arg(0) else {
        return Ok(None);
    };
    let hits = counter(call, this, "hitCount");
    let misses = counter(call, this, "missCount");
    let accesses = hits + misses;
    let hit_percent = if accesses != 0 {
        100 * hits / accesses
    } else {
        0
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        format!(
            "LruCache[maxSize={},hits={},misses={},hitRate={}%]",
            counter(call, this, "maxSize"),
            hits,
            misses,
            hit_percent
        ),
    )))))
}
