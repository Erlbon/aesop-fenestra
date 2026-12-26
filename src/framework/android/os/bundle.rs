use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::reflect_impl::{
    class_reference_descriptor_from_value, BOOT_CLASS_LOADER,
};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

// cite: frameworks-base Parcelable.java#Parcelable
// cite: frameworks-base BaseBundle.java#BaseBundle
// cite: frameworks-base Bundle.java#Bundle
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/os/Parcelable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/BaseBundle;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base BaseBundle.java#containsKey
            MethodSpec {
                name: "containsKey",
                proto: "(Ljava/lang/String;)Z",
                handler: contains_key,
            },
            // cite: frameworks-base BaseBundle.java#size
            MethodSpec {
                name: "size",
                proto: "()I",
                handler: size,
            },
            // cite: frameworks-base BaseBundle.java#isEmpty
            MethodSpec {
                name: "isEmpty",
                proto: "()Z",
                handler: is_empty,
            },
            // cite: frameworks-base BaseBundle.java#putString
            MethodSpec {
                name: "putString",
                proto: "(Ljava/lang/String;Ljava/lang/String;)V",
                handler: put_string,
            },
            // cite: frameworks-base BaseBundle.java#getString
            MethodSpec {
                name: "getString",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: get_string,
            },
            MethodSpec {
                name: "getString",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                handler: get_string,
            },
            // cite: frameworks-base BaseBundle.java#getInt, getLong, getFloat, getDouble, getBoolean
            MethodSpec {
                name: "getBoolean",
                proto: "(Ljava/lang/String;)Z",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getBoolean",
                proto: "(Ljava/lang/String;Z)Z",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getInt",
                proto: "(Ljava/lang/String;)I",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getInt",
                proto: "(Ljava/lang/String;I)I",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getLong",
                proto: "(Ljava/lang/String;)J",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getLong",
                proto: "(Ljava/lang/String;J)J",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getFloat",
                proto: "(Ljava/lang/String;)F",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getFloat",
                proto: "(Ljava/lang/String;F)F",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getDouble",
                proto: "(Ljava/lang/String;)D",
                handler: get_scalar,
            },
            MethodSpec {
                name: "getDouble",
                proto: "(Ljava/lang/String;D)D",
                handler: get_scalar,
            },
            // cite: frameworks-base BaseBundle.java#putBoolean, putInt, putLong, putDouble
            MethodSpec {
                name: "putBoolean",
                proto: "(Ljava/lang/String;Z)V",
                handler: put_scalar,
            },
            MethodSpec {
                name: "putInt",
                proto: "(Ljava/lang/String;I)V",
                handler: put_scalar,
            },
            MethodSpec {
                name: "putLong",
                proto: "(Ljava/lang/String;J)V",
                handler: put_scalar,
            },
            MethodSpec {
                name: "putFloat",
                proto: "(Ljava/lang/String;F)V",
                handler: put_scalar,
            },
            MethodSpec {
                name: "putDouble",
                proto: "(Ljava/lang/String;D)V",
                handler: put_scalar,
            },
            // cite: frameworks-base BaseBundle.java#putBooleanArray, putIntArray, putLongArray, putDoubleArray, putStringArray
            MethodSpec {
                name: "putBooleanArray",
                proto: "(Ljava/lang/String;[Z)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putIntArray",
                proto: "(Ljava/lang/String;[I)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putLongArray",
                proto: "(Ljava/lang/String;[J)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putDoubleArray",
                proto: "(Ljava/lang/String;[D)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putStringArray",
                proto: "(Ljava/lang/String;[Ljava/lang/String;)V",
                handler: put_typed_object,
            },
            // cite: frameworks-base BaseBundle.java#getStringArray
            MethodSpec {
                name: "getStringArray",
                proto: "(Ljava/lang/String;)[Ljava/lang/String;",
                handler: get_object_entry,
            },
            // cite: frameworks-base BaseBundle.java#get
            MethodSpec {
                name: "get",
                proto: "(Ljava/lang/String;)Ljava/lang/Object;",
                handler: get_object,
            },
            // cite: frameworks-base BaseBundle.java#keySet
            MethodSpec {
                name: "keySet",
                proto: "()Ljava/util/Set;",
                handler: key_set,
            },
            MethodSpec {
                name: "putSerializable",
                proto: "(Ljava/lang/String;Ljava/io/Serializable;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putParcelable",
                proto: "(Ljava/lang/String;Landroid/os/Parcelable;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putParcelableArray",
                proto: "(Ljava/lang/String;[Landroid/os/Parcelable;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putParcelableArrayList",
                proto: "(Ljava/lang/String;Ljava/util/ArrayList;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putStringArrayList",
                proto: "(Ljava/lang/String;Ljava/util/ArrayList;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putBundle",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;)V",
                handler: put_typed_object,
            },
        ],
    },
    // cite: frameworks-base PersistableBundle.java#PersistableBundle
    FrameworkClassSpec {
        descriptor: "Landroid/os/PersistableBundle;",
        superclass: Some("Landroid/os/BaseBundle;"),
        interfaces: &["Ljava/lang/Cloneable;", "Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_empty,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init_empty,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/os/Bundle;",
        superclass: Some("Landroid/os/BaseBundle;"),
        interfaces: &["Ljava/lang/Cloneable;", "Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Bundle.java#Bundle
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init_empty,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: init_empty,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/os/Bundle;)V",
                handler: init_copy,
            },
            // cite: frameworks-base Bundle.java#clone
            MethodSpec {
                name: "clone",
                proto: "()Ljava/lang/Object;",
                handler: clone_bundle,
            },
            // cite: frameworks-base Bundle.java#putSerializable, putParcelable
            MethodSpec {
                name: "putSerializable",
                proto: "(Ljava/lang/String;Ljava/io/Serializable;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putParcelable",
                proto: "(Ljava/lang/String;Landroid/os/Parcelable;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putParcelableArray",
                proto: "(Ljava/lang/String;[Landroid/os/Parcelable;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putParcelableArrayList",
                proto: "(Ljava/lang/String;Ljava/util/ArrayList;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putStringArrayList",
                proto: "(Ljava/lang/String;Ljava/util/ArrayList;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putBundle",
                proto: "(Ljava/lang/String;Landroid/os/Bundle;)V",
                handler: put_typed_object,
            },
            // cite: frameworks-base Bundle.java#putIntegerArrayList, putSparseParcelableArray
            MethodSpec {
                name: "putIntegerArrayList",
                proto: "(Ljava/lang/String;Ljava/util/ArrayList;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putSparseParcelableArray",
                proto: "(Ljava/lang/String;Landroid/util/SparseArray;)V",
                handler: put_typed_object,
            },
            // cite: frameworks-base Bundle.java#putByte, putChar, putShort
            MethodSpec {
                name: "putByte",
                proto: "(Ljava/lang/String;B)V",
                handler: put_scalar,
            },
            MethodSpec {
                name: "putChar",
                proto: "(Ljava/lang/String;C)V",
                handler: put_scalar,
            },
            MethodSpec {
                name: "putShort",
                proto: "(Ljava/lang/String;S)V",
                handler: put_scalar,
            },
            // cite: frameworks-base Bundle.java#putByteArray, putCharArray, putShortArray, putFloatArray
            MethodSpec {
                name: "putByteArray",
                proto: "(Ljava/lang/String;[B)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putCharArray",
                proto: "(Ljava/lang/String;[C)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putShortArray",
                proto: "(Ljava/lang/String;[S)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putFloatArray",
                proto: "(Ljava/lang/String;[F)V",
                handler: put_typed_object,
            },
            // cite: frameworks-base Bundle.java#putBinder, putSize, putSizeF
            MethodSpec {
                name: "putBinder",
                proto: "(Ljava/lang/String;Landroid/os/IBinder;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putSize",
                proto: "(Ljava/lang/String;Landroid/util/Size;)V",
                handler: put_typed_object,
            },
            MethodSpec {
                name: "putSizeF",
                proto: "(Ljava/lang/String;Landroid/util/SizeF;)V",
                handler: put_typed_object,
            },
            // cite: frameworks-base Bundle.java#getSerializable
            MethodSpec {
                name: "getSerializable",
                proto: "(Ljava/lang/String;)Ljava/io/Serializable;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#getParcelableArray
            MethodSpec {
                name: "getParcelableArray",
                proto: "(Ljava/lang/String;)[Landroid/os/Parcelable;",
                handler: get_object_entry,
            },
            MethodSpec {
                name: "getParcelableArray",
                proto: "(Ljava/lang/String;Ljava/lang/Class;)[Ljava/lang/Object;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#getParcelable
            MethodSpec {
                name: "getParcelable",
                proto: "(Ljava/lang/String;)Landroid/os/Parcelable;",
                handler: get_object_entry,
            },
            MethodSpec {
                name: "getParcelable",
                proto: "(Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#getIntegerArrayList, getSparseParcelableArray
            MethodSpec {
                name: "getIntegerArrayList",
                proto: "(Ljava/lang/String;)Ljava/util/ArrayList;",
                handler: get_object_entry,
            },
            MethodSpec {
                name: "getSparseParcelableArray",
                proto: "(Ljava/lang/String;)Landroid/util/SparseArray;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#getBundle
            MethodSpec {
                name: "getBundle",
                proto: "(Ljava/lang/String;)Landroid/os/Bundle;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#remove
            MethodSpec {
                name: "remove",
                proto: "(Ljava/lang/String;)V",
                handler: remove_entry,
            },
            // cite: frameworks-base Bundle.java#putAll
            MethodSpec {
                name: "putAll",
                proto: "(Landroid/os/Bundle;)V",
                handler: put_all,
            },
            // cite: frameworks-base Bundle.java#putCharSequence, getCharSequence
            MethodSpec {
                name: "putCharSequence",
                proto: "(Ljava/lang/String;Ljava/lang/CharSequence;)V",
                handler: put_char_sequence,
            },
            MethodSpec {
                name: "getCharSequence",
                proto: "(Ljava/lang/String;)Ljava/lang/CharSequence;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#putCharSequenceArray, getCharSequenceArray
            MethodSpec {
                name: "putCharSequenceArray",
                proto: "(Ljava/lang/String;[Ljava/lang/CharSequence;)V",
                handler: put_char_sequence,
            },
            MethodSpec {
                name: "getCharSequenceArray",
                proto: "(Ljava/lang/String;)[Ljava/lang/CharSequence;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#getParcelableArrayList, getStringArrayList
            MethodSpec {
                name: "getParcelableArrayList",
                proto: "(Ljava/lang/String;)Ljava/util/ArrayList;",
                handler: get_object_entry,
            },
            MethodSpec {
                name: "getStringArrayList",
                proto: "(Ljava/lang/String;)Ljava/util/ArrayList;",
                handler: get_object_entry,
            },
            // cite: frameworks-base Bundle.java#setClassLoader
            MethodSpec {
                name: "setClassLoader",
                proto: "(Ljava/lang/ClassLoader;)V",
                handler: set_class_loader,
            },
            // cite: frameworks-base Bundle.java#getClassLoader
            MethodSpec {
                name: "getClassLoader",
                proto: "()Ljava/lang/ClassLoader;",
                handler: get_class_loader,
            },
        ],
    },
];

// cite: frameworks-base BaseBundle.java#mClassLoader
pub(crate) fn bundle_class_loader_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Bundle;".to_owned(),
        type_descriptor: "Ljava/lang/ClassLoader;".to_owned(),
        name: "mClassLoader".to_owned(),
    }
}

// cite: frameworks-base BaseBundle.java#setClassLoader
fn set_class_loader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bundle, loader]) = call.args() else {
        return Ok(None);
    };
    call.write_field(bundle, &bundle_class_loader_field(), loader.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base BaseBundle.java#BaseBundle, getClassLoader
fn get_class_loader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bundle]) = call.args() else {
        return Ok(None);
    };
    let loader = call
        .read_field(bundle, &bundle_class_loader_field())
        .unwrap_or_else(|| DexValue::Reference(BOOT_CLASS_LOADER.into()));
    Ok(Some(DexExecutionResult::Value(loader)))
}

fn contains_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|invocation| call.vm().bundle_contains_key(invocation))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

fn size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = call
        .invocation()
        .and_then(|invocation| call.vm().bundle_size(invocation))
        .unwrap_or(0);
    Ok(Some(DexExecutionResult::Int(value)))
}

fn is_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .bundle_is_empty(invocation)
        .map(DexExecutionResult::Int))
}

fn put_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().write_bundle_string(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .read_bundle_string(invocation)
        .map(DexExecutionResult::Value))
}

fn get_scalar(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let (box_descriptor, default_value) = match call.method().name.as_str() {
        "getBoolean" => ("Ljava/lang/Boolean;", DexValue::Int(0)),
        "getInt" => ("Ljava/lang/Integer;", DexValue::Int(0)),
        "getLong" => ("Ljava/lang/Long;", DexValue::Long(0)),
        "getFloat" => ("Ljava/lang/Float;", DexValue::Float(0.0)),
        "getDouble" => (
            "Ljava/lang/Double;",
            DexValue::Long(0.0f64.to_bits() as i64),
        ),
        _ => return Ok(None),
    };
    let Some(value) = call
        .vm()
        .read_bundle_scalar(invocation, box_descriptor, default_value)
    else {
        return Ok(None);
    };
    let result = match value {
        DexValue::Int(value) => DexExecutionResult::Int(value),
        DexValue::Long(value) => DexExecutionResult::Value(DexValue::Long(value)),
        DexValue::Float(value) => DexExecutionResult::Value(DexValue::Float(value)),
        _ => return Ok(None),
    };
    Ok(Some(result))
}

fn put_scalar(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(invocation), Some(primitive)) =
        (call.invocation(), call.method().proto.parameters.get(1))
    else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_bundle_scalar(invocation, primitive)
        .map(|()| DexExecutionResult::Void))
}

fn put_typed_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_bundle_object(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .bundle_get(invocation)
        .map(DexExecutionResult::Value))
}

fn key_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .bundle_key_set(invocation, call.depth())?
        .map(DexExecutionResult::Value))
}

fn init_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().initialize_bundle(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn init_copy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_bundle_copy(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Bundle.java#clone
fn clone_bundle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(source) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.vm().copied_bundle(source),
    )))
}

// cite: frameworks-base BaseBundle.java#get, getValueAt, getStringArray
// cite: frameworks-base Bundle.java#getParcelable, getParcelableArray, getParcelableArrayList, getSparseParcelableArray, getSerializable, getBundle
fn get_object_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let expected = match (call.method().name.as_str(), call.arg(2)) {
        ("getParcelableArray", _) => "[Landroid/os/Parcelable;",
        (_, Some(class)) => match class_reference_descriptor_from_value(class) {
            Some(descriptor) => descriptor,
            None => return Ok(None),
        },
        _ => &call.method().proto.return_type,
    };
    let value = call
        .invocation()
        .and_then(|invocation| call.vm().bundle_get_object_entry(invocation))
        .filter(|value| {
            call.value_class_descriptor(value)
                .is_some_and(|class| call.vm().descriptor_matches_type(class, expected))
        })
        .unwrap_or(DexValue::Null);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn remove_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().remove_bundle_entry(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn put_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(invocation) = call.invocation() {
        if call.vm().bundle_put_all(invocation).is_none() {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn put_char_sequence(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_bundle_char_sequence(invocation)
        .map(|()| DexExecutionResult::Void))
}
