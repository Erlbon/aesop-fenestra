use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base LongSparseArray.java#LongSparseArray
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/util/LongSparseArray;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/lang/Cloneable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base LongSparseArray.java#LongSparseArray, clear
        MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: clear,
        },
        MethodSpec {
            name: "clear",
            proto: "()V",
            handler: clear,
        },
        // cite: frameworks-base LongSparseArray.java#put
        MethodSpec {
            name: "put",
            proto: "(JLjava/lang/Object;)V",
            handler: put,
        },
        // cite: frameworks-base LongSparseArray.java#get
        MethodSpec {
            name: "get",
            proto: "(J)Ljava/lang/Object;",
            handler: get,
        },
        // cite: frameworks-base LongSparseArray.java#size
        MethodSpec {
            name: "size",
            proto: "()I",
            handler: size,
        },
        // cite: frameworks-base LongSparseArray.java#keyAt
        MethodSpec {
            name: "keyAt",
            proto: "(I)J",
            handler: key_at,
        },
        // cite: frameworks-base LongSparseArray.java#valueAt
        MethodSpec {
            name: "valueAt",
            proto: "(I)Ljava/lang/Object;",
            handler: value_at,
        },
        // cite: frameworks-base LongSparseArray.java#removeAt
        MethodSpec {
            name: "removeAt",
            proto: "(I)V",
            handler: remove_at,
        },
    ],
}];

fn with_entries<T>(
    call: &FrameworkCall<'_>,
    action: impl FnOnce(&mut Vec<(i64, DexValue)>) -> Option<T>,
) -> Option<T> {
    let key = call.value_identity_key(call.arg(0)?);
    let mut collections = call.collections_mut();
    action(
        collections
            .long_sparse_array_entries
            .entry(key)
            .or_default(),
    )
}

fn index_arg(call: &FrameworkCall<'_>) -> Option<usize> {
    match call.arg(1)? {
        DexValue::Int(index) => usize::try_from(*index).ok(),
        _ => None,
    }
}

fn clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(with_entries(call, |entries| {
        entries.clear();
        Some(DexExecutionResult::Void)
    }))
}

fn put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Long(key), .., value]) = call.args() else {
        return Ok(None);
    };
    Ok(with_entries(call, |entries| {
        match entries.binary_search_by_key(key, |(key, _)| *key) {
            Ok(index) => entries[index].1 = value.clone(),
            Err(index) => entries.insert(index, (*key, value.clone())),
        }
        Some(DexExecutionResult::Void)
    }))
}

fn get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(key)) = call.arg(1) else {
        return Ok(None);
    };
    Ok(with_entries(call, |entries| {
        let value = entries
            .binary_search_by_key(key, |(key, _)| *key)
            .map_or(DexValue::Null, |index| entries[index].1.clone());
        Some(DexExecutionResult::Value(value))
    }))
}

fn size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(with_entries(call, |entries| {
        i32::try_from(entries.len())
            .ok()
            .map(DexExecutionResult::Int)
    }))
}

fn key_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(index) = index_arg(call) else {
        return Ok(None);
    };
    Ok(with_entries(call, |entries| {
        let (key, _) = entries.get(index)?;
        Some(DexExecutionResult::Value(DexValue::Long(*key)))
    }))
}

fn value_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(index) = index_arg(call) else {
        return Ok(None);
    };
    Ok(with_entries(call, |entries| {
        let (_, value) = entries.get(index)?;
        Some(DexExecutionResult::Value(value.clone()))
    }))
}

fn remove_at(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(index) = index_arg(call) else {
        return Ok(None);
    };
    Ok(with_entries(call, |entries| {
        (index < entries.len()).then(|| {
            entries.remove(index);
            DexExecutionResult::Void
        })
    }))
}
