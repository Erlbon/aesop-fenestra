use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base TypedArray.java#TypedArray
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/content/res/TypedArray;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/lang/AutoCloseable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base TypedArray.java#hasValue
        MethodSpec {
            name: "hasValue",
            proto: "(I)Z",
            handler: has_value,
        },
        // cite: frameworks-base TypedArray.java#getBoolean
        MethodSpec {
            name: "getBoolean",
            proto: "(IZ)Z",
            handler: get_boolean,
        },
        // cite: frameworks-base TypedArray.java#getIndexCount
        MethodSpec {
            name: "getIndexCount",
            proto: "()I",
            handler: get_index_count,
        },
        // cite: frameworks-base TypedArray.java#getIndex
        MethodSpec {
            name: "getIndex",
            proto: "(I)I",
            handler: get_index,
        },
        // cite: frameworks-base TypedArray.java#getChangingConfigurations
        MethodSpec {
            name: "getChangingConfigurations",
            proto: "()I",
            handler: get_changing_configurations,
        },
        // cite: frameworks-base TypedArray.java#getResources
        MethodSpec {
            name: "getResources",
            proto: "()Landroid/content/res/Resources;",
            handler: get_resources,
        },
        // cite: frameworks-base TypedArray.java#getResourceId
        MethodSpec {
            name: "getResourceId",
            proto: "(II)I",
            handler: get_resource_id,
        },
        // cite: frameworks-base TypedArray.java#getInt, getInteger
        MethodSpec {
            name: "getInt",
            proto: "(II)I",
            handler: get_int,
        },
        MethodSpec {
            name: "getInteger",
            proto: "(II)I",
            handler: get_int,
        },
        // cite: frameworks-base TypedArray.java#getColor
        MethodSpec {
            name: "getColor",
            proto: "(II)I",
            handler: get_color,
        },
        // cite: frameworks-base TypedArray.java#getFloat
        MethodSpec {
            name: "getFloat",
            proto: "(IF)F",
            handler: get_float,
        },
        // cite: frameworks-base TypedArray.java#getDimension
        MethodSpec {
            name: "getDimension",
            proto: "(IF)F",
            handler: get_dimension,
        },
        // cite: frameworks-base TypedArray.java#getDimensionPixelOffset
        MethodSpec {
            name: "getDimensionPixelOffset",
            proto: "(II)I",
            handler: get_dimension_pixel_offset,
        },
        // cite: frameworks-base TypedArray.java#getDimensionPixelSize
        MethodSpec {
            name: "getDimensionPixelSize",
            proto: "(II)I",
            handler: get_dimension_pixel_size,
        },
        // cite: frameworks-base TypedArray.java#getLayoutDimension
        MethodSpec {
            name: "getLayoutDimension",
            proto: "(II)I",
            handler: get_layout_dimension,
        },
        // cite: frameworks-base TypedArray.java#getText
        MethodSpec {
            name: "getText",
            proto: "(I)Ljava/lang/CharSequence;",
            handler: get_text,
        },
        // cite: frameworks-base TypedArray.java#getString
        MethodSpec {
            name: "getString",
            proto: "(I)Ljava/lang/String;",
            handler: get_string,
        },
        // cite: frameworks-base TypedArray.java#getTextArray
        MethodSpec {
            name: "getTextArray",
            proto: "(I)[Ljava/lang/CharSequence;",
            handler: get_text_array,
        },
        // cite: frameworks-base TypedArray.java#getColorStateList
        MethodSpec {
            name: "getColorStateList",
            proto: "(I)Landroid/content/res/ColorStateList;",
            handler: get_color_state_list,
        },
        // cite: frameworks-base TypedArray.java#getDrawable
        MethodSpec {
            name: "getDrawable",
            proto: "(I)Landroid/graphics/drawable/Drawable;",
            handler: get_drawable,
        },
        // cite: frameworks-base TypedArray.java#getValue
        MethodSpec {
            name: "getValue",
            proto: "(ILandroid/util/TypedValue;)Z",
            handler: get_value,
        },
        // cite: frameworks-base TypedArray.java#peekValue
        MethodSpec {
            name: "peekValue",
            proto: "(I)Landroid/util/TypedValue;",
            handler: peek_value,
        },
        // cite: frameworks-base TypedArray.java#recycle
        MethodSpec {
            name: "recycle",
            proto: "()V",
            handler: recycle,
        },
    ],
}];

fn check_receiver(call: &FrameworkCall<'_>) -> Option<()> {
    let args = call.args()?;
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return None;
    }
    Some(())
}

fn has_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_has_value(invocation)
        .map(DexExecutionResult::Int))
}

fn get_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_boolean(invocation)?
        .map(DexExecutionResult::Int))
}

fn get_index_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if check_receiver(call).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn get_index(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let DexValue::Int(index) = args[1] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(index)))
}

fn get_changing_configurations(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if check_receiver(call).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(0)))
}

fn get_resources(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if check_receiver(call).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/Resources;.bootstrap"),
    ))))
}

fn get_resource_id(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_resource_id(invocation)
        .map(DexExecutionResult::Int))
}

fn get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_int(invocation)
        .map(DexExecutionResult::Int))
}

fn get_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().typed_array_get_color(invocation) {
        Ok(Some(result)) => Ok(Some(result)),
        Ok(None) => Ok(None),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_float(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_dimension(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn get_dimension_pixel_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(result) = call.vm().typed_array_get_dimension_pixel_offset(invocation) else {
        return Ok(None);
    };
    match result {
        Ok(value) => Ok(Some(DexExecutionResult::Int(value))),
        Err(ex_desc) => Ok(Some(DexExecutionResult::Throw(call.alloc_object(ex_desc)))),
    }
}

fn get_dimension_pixel_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(result) = call.vm().typed_array_get_dimension_pixel_size(invocation) else {
        return Ok(None);
    };
    match result {
        Ok(value) => Ok(Some(DexExecutionResult::Int(value))),
        Err(ex_desc) => Ok(Some(DexExecutionResult::Throw(call.alloc_object(ex_desc)))),
    }
}

fn get_layout_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_layout_dimension(invocation)
        .map(DexExecutionResult::Int))
}

fn get_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().typed_array_get_text(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_for_request(invocation, "text"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().typed_array_get_text(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "string"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_text_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().typed_array_get_text_array(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "text array"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_color_state_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().typed_array_get_color_state_list(invocation) {
        Ok(Some(result)) => Ok(Some(result)),
        Ok(None) => Ok(None),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .typed_array_get_drawable(invocation)
        .map(DexExecutionResult::Value))
}

fn get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().typed_array_get_value(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Int(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "typed value"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn peek_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let value = call
        .vm()
        .allocate_object("Landroid/util/TypedValue;".to_owned());
    let mut request = invocation.clone();
    request.arguments.push(value.clone());
    match call.vm().typed_array_get_value(&request) {
        Ok(Some(0)) => Ok(Some(DexExecutionResult::Value(DexValue::Null))),
        Ok(Some(_)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(None),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn recycle(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if check_receiver(call).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}
