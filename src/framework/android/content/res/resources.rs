use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::content::context::obtain_attribute_set_styled_attributes;
use crate::framework::java::io::streams::byte_array_input_stream;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};
use crate::resource_table::ResourceName;

// cite: frameworks-base AssetManager2.cpp#BuildDynamicRefTable
const FRAMEWORK_PACKAGE_ID: u32 = 0x01;

// cite: frameworks-base Resources.java#Resources, Theme, NotFoundException
// cite: frameworks-base XmlResourceParser.java#XmlResourceParser
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/Resources;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Resources.java#getDrawable
            // cite: androidx ImageResources.android.kt#imageResource
            MethodSpec {
                name: "getDrawable",
                proto: "(I)Landroid/graphics/drawable/Drawable;",
                handler: get_drawable,
            },
            MethodSpec {
                name: "getDrawable",
                proto:
                    "(ILandroid/content/res/Resources$Theme;)Landroid/graphics/drawable/Drawable;",
                handler: get_drawable,
            },
            // cite: frameworks-base Resources.java#getSystem
            MethodSpec {
                name: "getSystem",
                proto: "()Landroid/content/res/Resources;",
                handler: get_system,
            },
            // cite: frameworks-base Resources.java#getAssets
            MethodSpec {
                name: "getAssets",
                proto: "()Landroid/content/res/AssetManager;",
                handler: get_assets,
            },
            // cite: frameworks-base Resources.java#obtainAttributes
            MethodSpec {
                name: "obtainAttributes",
                proto: "(Landroid/util/AttributeSet;[I)Landroid/content/res/TypedArray;",
                handler: obtain_attributes,
            },
            // cite: frameworks-base Resources.java#openRawResource
            MethodSpec {
                name: "openRawResource",
                proto: "(I)Ljava/io/InputStream;",
                handler: open_raw_resource,
            },
            // cite: frameworks-base Resources.java#openRawResourceFd
            MethodSpec {
                name: "openRawResourceFd",
                proto: "(I)Landroid/content/res/AssetFileDescriptor;",
                handler: open_raw_resource_fd,
            },
            // cite: frameworks-base Resources.java#getIdentifier
            MethodSpec {
                name: "getIdentifier",
                proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
                handler: get_identifier,
            },
            // cite: frameworks-base Resources.java#getDimension
            MethodSpec {
                name: "getDimension",
                proto: "(I)F",
                handler: get_dimension,
            },
            // cite: frameworks-base Resources.java#getDimensionPixelOffset
            MethodSpec {
                name: "getDimensionPixelOffset",
                proto: "(I)I",
                handler: get_dimension_pixel_offset,
            },
            // cite: frameworks-base Resources.java#getDimensionPixelSize
            MethodSpec {
                name: "getDimensionPixelSize",
                proto: "(I)I",
                handler: get_dimension_pixel_size,
            },
            // cite: frameworks-base Resources.java#getInteger
            MethodSpec {
                name: "getInteger",
                proto: "(I)I",
                handler: get_integer,
            },
            // cite: frameworks-base Resources.java#getBoolean
            MethodSpec {
                name: "getBoolean",
                proto: "(I)Z",
                handler: get_boolean,
            },
            // cite: frameworks-base Resources.java#getString
            MethodSpec {
                name: "getString",
                proto: "(I)Ljava/lang/String;",
                handler: get_string,
            },
            MethodSpec {
                name: "getString",
                proto: "(I[Ljava/lang/Object;)Ljava/lang/String;",
                handler: get_formatted_string,
            },
            // cite: frameworks-base Resources.java#getQuantityText, getQuantityString
            MethodSpec {
                name: "getQuantityText",
                proto: "(II)Ljava/lang/CharSequence;",
                handler: get_quantity_text,
            },
            MethodSpec {
                name: "getQuantityString",
                proto: "(II)Ljava/lang/String;",
                handler: get_quantity_text,
            },
            MethodSpec {
                name: "getQuantityString",
                proto: "(II[Ljava/lang/Object;)Ljava/lang/String;",
                handler: get_formatted_quantity_string,
            },
            // cite: frameworks-base Resources.java#getStringArray
            MethodSpec {
                name: "getStringArray",
                proto: "(I)[Ljava/lang/String;",
                handler: get_string_array,
            },
            // cite: frameworks-base Resources.java#getText
            MethodSpec {
                name: "getText",
                proto: "(I)Ljava/lang/CharSequence;",
                handler: get_text,
            },
            // cite: frameworks-base Resources.java#getColor, getColorStateList
            MethodSpec {
                name: "getColor",
                proto: "(I)I",
                handler: get_color,
            },
            MethodSpec {
                name: "getColor",
                proto: "(ILandroid/content/res/Resources$Theme;)I",
                handler: get_color,
            },
            MethodSpec {
                name: "getColorStateList",
                proto: "(I)Landroid/content/res/ColorStateList;",
                handler: get_color_state_list,
            },
            MethodSpec {
                name: "getColorStateList",
                proto:
                    "(ILandroid/content/res/Resources$Theme;)Landroid/content/res/ColorStateList;",
                handler: get_color_state_list,
            },
            // cite: frameworks-base Resources.java#getDisplayMetrics
            MethodSpec {
                name: "getDisplayMetrics",
                proto: "()Landroid/util/DisplayMetrics;",
                handler: get_display_metrics,
            },
            // cite: frameworks-base Resources.java#getResourceName
            MethodSpec {
                name: "getResourceName",
                proto: "(I)Ljava/lang/String;",
                handler: get_resource_name,
            },
            // cite: frameworks-base Resources.java#getResourceTypeName, getResourceEntryName
            MethodSpec {
                name: "getResourceTypeName",
                proto: "(I)Ljava/lang/String;",
                handler: get_resource_type_name,
            },
            MethodSpec {
                name: "getResourceEntryName",
                proto: "(I)Ljava/lang/String;",
                handler: get_resource_entry_name,
            },
            // cite: frameworks-base Resources.java#getResourcePackageName
            MethodSpec {
                name: "getResourcePackageName",
                proto: "(I)Ljava/lang/String;",
                handler: get_resource_package_name,
            },
            // cite: frameworks-base Resources.java#getValue
            MethodSpec {
                name: "getValue",
                proto: "(ILandroid/util/TypedValue;Z)V",
                handler: get_value,
            },
            // cite: frameworks-base Resources.java#getLayout, getXml
            MethodSpec {
                name: "getLayout",
                proto: "(I)Landroid/content/res/XmlResourceParser;",
                handler: get_layout,
            },
            MethodSpec {
                name: "getXml",
                proto: "(I)Landroid/content/res/XmlResourceParser;",
                handler: get_layout,
            },
            // cite: frameworks-base Resources.java#getConfiguration
            MethodSpec {
                name: "getConfiguration",
                proto: "()Landroid/content/res/Configuration;",
                handler: get_configuration,
            },
            // cite: frameworks-base Resources.java#updateConfiguration
            MethodSpec {
                name: "updateConfiguration",
                proto: "(Landroid/content/res/Configuration;Landroid/util/DisplayMetrics;)V",
                handler: update_configuration,
            },
            // cite: frameworks-base Resources.java#newTheme
            MethodSpec {
                name: "newTheme",
                proto: "()Landroid/content/res/Resources$Theme;",
                handler: new_theme,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/Resources$Theme;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Resources.java#resolveAttribute
            MethodSpec {
                name: "resolveAttribute",
                proto: "(ILandroid/util/TypedValue;Z)Z",
                handler: theme_resolve_attribute,
            },
            // cite: frameworks-base Resources.java#applyStyle
            MethodSpec {
                name: "applyStyle",
                proto: "(IZ)V",
                handler: theme_apply_style,
            },
            // cite: frameworks-base Resources.java#setTo
            MethodSpec {
                name: "setTo",
                proto: "(Landroid/content/res/Resources$Theme;)V",
                handler: theme_set_to,
            },
            // cite: frameworks-base Resources.java#obtainStyledAttributes
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "([I)Landroid/content/res/TypedArray;",
                handler: theme_obtain_styled_attributes,
            },
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "(I[I)Landroid/content/res/TypedArray;",
                handler: theme_obtain_styled_attributes_for_style,
            },
            MethodSpec {
                name: "obtainStyledAttributes",
                proto: "(Landroid/util/AttributeSet;[III)Landroid/content/res/TypedArray;",
                handler: obtain_attribute_set_styled_attributes,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/Resources$NotFoundException;",
        superclass: Some("Ljava/lang/RuntimeException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/XmlResourceParser;",
        superclass: None,
        interfaces: &[
            "Lorg/xmlpull/v1/XmlPullParser;",
            "Landroid/util/AttributeSet;",
            "Ljava/lang/AutoCloseable;",
        ],
        modifiers: ACC_PUBLIC | ACC_INTERFACE,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base XmlResourceParser.java#XmlResourceParser, close
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: xml_parser_close,
            },
            MethodSpec {
                name: "getEventType",
                proto: "()I",
                handler: xml_parser_get_event_type,
            },
            MethodSpec {
                name: "next",
                proto: "()I",
                handler: xml_parser_next,
            },
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: xml_parser_get_name,
            },
            MethodSpec {
                name: "getDepth",
                proto: "()I",
                handler: xml_parser_get_depth,
            },
            MethodSpec {
                name: "getAttributeValue",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                handler: xml_parser_get_attribute_value,
            },
            // cite: frameworks-base XmlBlock.java#require
            MethodSpec {
                name: "require",
                proto: "(ILjava/lang/String;Ljava/lang/String;)V",
                handler: xml_parser_require,
            },
        ],
    },
];

fn get_drawable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 2 | 3) {
        return Ok(None);
    }
    let DexValue::Int(resource_id) = args[1] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        call.vm().drawable_resource_value(resource_id as u32),
    )))
}

fn get_system(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/Resources;.bootstrap"),
    ))))
}

// cite: frameworks-base Resources.java#getAssets
fn get_assets(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/AssetManager;.bootstrap"),
    ))))
}

fn obtain_attributes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_resources, attrs, styleable]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from(format!(
            "Landroid/content/res/TypedArray;:{}:{}",
            call.value_identity_key(attrs),
            call.value_identity_key(styleable),
        )),
    ))))
}

fn open_raw_resource(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(bytes) = call.vm().raw_resource_bytes(invocation) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(byte_array_input_stream(
        call, &bytes,
    )?)))
}

// cite: frameworks-base Resources.java#openRawResourceFd
fn open_raw_resource_fd(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(res_id)) = call.arg(1) else {
        return Ok(None);
    };
    let Some((path, bytes)) = call.vm().read_raw_resource_with_path(*res_id)? else {
        let ex = call.alloc_object("Landroid/content/res/Resources$NotFoundException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let afd = super::asset_manager::allocate_asset_fd(call, path, std::sync::Arc::from(bytes));
    Ok(Some(DexExecutionResult::Value(afd)))
}

fn get_identifier(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let name = match args.get(1) {
        Some(DexValue::String(name)) => name.as_ref(),
        _ => "",
    };
    let def_type = match args.get(2) {
        Some(DexValue::String(def_type)) => def_type.as_ref(),
        _ => "",
    };
    let def_package = match args.get(3) {
        Some(DexValue::String(def_package)) => def_package.as_ref(),
        _ => "",
    };
    Ok(Some(DexExecutionResult::Int(
        call.vm().resource_identifier(name, def_type, def_package),
    )))
}

fn get_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_dimension(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(DexValue::Float(value)))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "dimension"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_dimension_pixel_offset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_dimension_pixel_offset(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Int(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "dimension"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_dimension_pixel_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_dimension_pixel_size(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Int(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "dimension"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

// cite: frameworks-base Resources.java#getInteger
fn get_integer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_integer(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Int(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "integer"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_boolean(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_boolean(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Int(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "boolean"),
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
    match call.vm().context_string_resource(invocation) {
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

fn get_formatted_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call
        .vm()
        .context_formatted_string_resource(invocation, call.depth() + 1)
    {
        Ok(Some(result)) => Ok(Some(result)),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "string"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_quantity_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(resource_id), DexValue::Int(quantity)]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    Ok(Some(
        match vm.resolve_quantity_text(*resource_id as u32, *quantity) {
            Ok(Some(text)) => DexExecutionResult::Value(DexValue::String(Rc::from(text))),
            Ok(None) => DexExecutionResult::Throw(vm.resource_not_found_exception(format!(
                "Plural resource ID #0x{resource_id:x} quantity={quantity}"
            ))),
            Err(error) => DexExecutionResult::Throw(vm.resource_not_found_exception(error)),
        },
    ))
}

// cite: frameworks-base Resources.java#getQuantityString
fn get_formatted_quantity_string(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(resource_id), DexValue::Int(quantity), arguments]) = call.args()
    else {
        return Ok(None);
    };
    let vm = call.vm();
    let format = match vm.resolve_quantity_text(*resource_id as u32, *quantity) {
        Ok(Some(text)) => DexValue::String(Rc::from(text)),
        Ok(None) => {
            return Ok(Some(DexExecutionResult::Throw(
                vm.resource_not_found_exception(format!(
                    "Plural resource ID #0x{resource_id:x} quantity={quantity}"
                )),
            )))
        }
        Err(error) => {
            return Ok(Some(DexExecutionResult::Throw(
                vm.resource_not_found_exception(error),
            )))
        }
    };
    let formatted = vm.format_java_string(None, &format, arguments, call.depth() + 1)?;
    Ok(Some(
        formatted.map_or_else(|thrown| thrown, DexExecutionResult::Value),
    ))
}

fn get_string_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_string_array(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "string array"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_text(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().context_string_resource(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Value(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_for_request(invocation, "text"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_color(invocation) {
        Ok(Some(result)) => Ok(Some(result)),
        Ok(None) => Ok(None),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

// cite: frameworks-base Resources.java#getColorStateList
fn get_color_state_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_color_state_list(invocation) {
        Ok(result) => Ok(result),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_display_metrics(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/util/DisplayMetrics;.bootstrap"),
    ))))
}

// cite: frameworks-base ResourcesImpl.java#getResourceName, getResourceTypeName, getResourceEntryName
fn named_resource(
    call: &mut FrameworkCall<'_>,
    describe: fn(ResourceName) -> String,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(resource_id)) = call.arg(1) else {
        return Ok(None);
    };
    let resource_id = *resource_id as u32;
    if resource_id >> 24 == FRAMEWORK_PACKAGE_ID {
        return Ok(None);
    }
    let name = call.vm().resource_name(resource_id)?.map(describe);
    Ok(Some(match name {
        Some(name) => DexExecutionResult::Value(DexValue::String(Rc::from(name))),
        None => DexExecutionResult::Throw(call.vm().resource_not_found_exception(format!(
            "Unable to find resource ID #0x{resource_id:x}"
        ))),
    }))
}

fn get_resource_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    named_resource(call, |name| {
        format!("{}:{}/{}", name.package, name.type_name, name.entry)
    })
}

fn get_resource_type_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    named_resource(call, |name| name.type_name)
}

fn get_resource_entry_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    named_resource(call, |name| name.entry)
}

fn get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().resources_get_value(invocation) {
        Ok(Some(())) => Ok(Some(DexExecutionResult::Void)),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "typed value"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn get_layout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .resources_get_layout(invocation)
        .map(DexExecutionResult::Value))
}

fn get_configuration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    call.vm().write_bootstrap_configuration_fields();
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Landroid/content/res/Configuration;.bootstrap"),
    ))))
}

fn update_configuration(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .resources_update_configuration(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Resources.java#getResourcePackageName
fn get_resource_package_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(res_id)) = call.arg(1) else {
        return Ok(None);
    };
    let pkg = if (*res_id as u32) >> 24 == FRAMEWORK_PACKAGE_ID {
        "android".to_owned()
    } else {
        call.vm().bootstrap_process_name()
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        pkg,
    )))))
}

fn theme_resolve_attribute(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    match call.vm().theme_resolve_attribute(invocation) {
        Ok(Some(value)) => Ok(Some(DexExecutionResult::Int(value))),
        Ok(None) => Ok(Some(DexExecutionResult::Throw(
            call.vm()
                .resource_not_found_for_request(invocation, "theme attribute"),
        ))),
        Err(error) => Ok(Some(DexExecutionResult::Throw(
            call.vm().resource_not_found_exception(error),
        ))),
    }
}

fn theme_apply_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .theme_apply_style(invocation)
        .map(|()| DexExecutionResult::Void))
}

// cite: frameworks-base Resources.java#newTheme
fn new_theme(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.vm().resources_new_theme(),
    )))
}

// cite: frameworks-base Resources.java#setTo
fn theme_set_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .theme_set_to(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn theme_obtain_styled_attributes(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .theme_obtain_styled_attributes(invocation)
        .map(DexExecutionResult::Value))
}

fn theme_obtain_styled_attributes_for_style(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .theme_obtain_styled_attributes_for_style(invocation)
        .map(DexExecutionResult::Value))
}

fn xml_parser_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_resource_parser_close(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn xml_parser_get_event_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_event_type(invocation)
        .map(DexExecutionResult::Int))
}

fn xml_parser_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_next(invocation)
        .map(DexExecutionResult::Int))
}

fn xml_parser_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_name(invocation)
        .map(DexExecutionResult::Value))
}

fn xml_parser_require(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [_, DexValue::Int(expected), DexValue::Null | DexValue::Int(0), name] =
        invocation.arguments.as_slice()
    else {
        return Ok(None);
    };
    let mut receiver = invocation.clone();
    receiver.arguments.truncate(1);
    let Some(event) = call.vm().xml_pull_parser_event_type(&receiver) else {
        return Ok(None);
    };
    let name_matches = match name {
        DexValue::String(name) => {
            call.vm()
                .xml_pull_parser_name(&receiver)
                .and_then(|actual| call.vm().string_text(&actual))
                .as_deref()
                == Some(name)
        }
        _ => true,
    };
    if event == *expected && name_matches {
        return Ok(Some(DexExecutionResult::Void));
    }
    Ok(Some(DexExecutionResult::Throw(
        call.alloc_object("Lorg/xmlpull/v1/XmlPullParserException;"),
    )))
}

fn xml_parser_get_depth(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_depth(invocation)
        .map(DexExecutionResult::Int))
}

fn xml_parser_get_attribute_value(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .xml_pull_parser_attribute_value(invocation)
        .map(DexExecutionResult::Value))
}
