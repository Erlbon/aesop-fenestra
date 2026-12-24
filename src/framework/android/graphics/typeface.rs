use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
};

// cite: frameworks-base Typeface.java#Typeface, DEFAULT, DEFAULT_BOLD, SANS_SERIF, SERIF, MONOSPACE, defaultFromStyle, create, createFromAsset
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
// cite: frameworks-base Font.java#Builder, build, getStyle
// cite: frameworks-base FontFamily.java#Builder, build
// cite: frameworks-base Typeface.java#CustomFallbackBuilder, setStyle, build
FrameworkClassSpec { descriptor: "Landroid/graphics/fonts/Font$Builder;", superclass: Some("Ljava/lang/Object;"), interfaces: &[], modifiers: ACC_PUBLIC | ACC_FINAL, new_instance: None, enum_constants: &[], static_fields: &[], instance_fields: &[], methods: &[MethodSpec { name: "setWeight", proto: "(I)Landroid/graphics/fonts/Font$Builder;", handler: font_set_weight },MethodSpec { name: "setSlant", proto: "(I)Landroid/graphics/fonts/Font$Builder;", handler: font_set_slant },MethodSpec { name: "setTtcIndex", proto: "(I)Landroid/graphics/fonts/Font$Builder;", handler: font_set_ttc_index },MethodSpec { name: "setFontVariationSettings", proto: "(Ljava/lang/String;)Landroid/graphics/fonts/Font$Builder;", handler: font_set_variations },MethodSpec { name: "<init>", proto: "(Landroid/content/res/Resources;I)V", handler: font_builder_init },MethodSpec { name: "build", proto: "()Landroid/graphics/fonts/Font;", handler: font_builder_build },] },
FrameworkClassSpec { descriptor: "Landroid/graphics/fonts/Font;", superclass: Some("Ljava/lang/Object;"), interfaces: &[], modifiers: ACC_PUBLIC | ACC_FINAL, new_instance: None, enum_constants: &[], static_fields: &[], instance_fields: &[], methods: &[MethodSpec { name: "getStyle", proto: "()Landroid/graphics/fonts/FontStyle;", handler: font_get_style },] },
FrameworkClassSpec { descriptor: "Landroid/graphics/fonts/FontStyle;", superclass: Some("Ljava/lang/Object;"), interfaces: &[], modifiers: ACC_PUBLIC | ACC_FINAL, new_instance: None, enum_constants: &[], static_fields: &[], instance_fields: &[], methods: &[MethodSpec { name: "<init>", proto: "(II)V", handler: font_style_init },MethodSpec { name: "getWeight", proto: "()I", handler: font_style_weight },MethodSpec { name: "getSlant", proto: "()I", handler: font_style_slant },] },
FrameworkClassSpec { descriptor: "Landroid/graphics/fonts/FontFamily$Builder;", superclass: Some("Ljava/lang/Object;"), interfaces: &[], modifiers: ACC_PUBLIC | ACC_FINAL, new_instance: None, enum_constants: &[], static_fields: &[], instance_fields: &[], methods: &[MethodSpec { name: "addFont", proto: "(Landroid/graphics/fonts/Font;)Landroid/graphics/fonts/FontFamily$Builder;", handler: font_family_add },MethodSpec { name: "<init>", proto: "(Landroid/graphics/fonts/Font;)V", handler: font_family_init },MethodSpec { name: "build", proto: "()Landroid/graphics/fonts/FontFamily;", handler: font_family_build },] },
FrameworkClassSpec { descriptor: "Landroid/graphics/fonts/FontFamily;", superclass: Some("Ljava/lang/Object;"), interfaces: &[], modifiers: ACC_PUBLIC | ACC_FINAL, new_instance: None, enum_constants: &[], static_fields: &[], instance_fields: &[], methods: &[MethodSpec { name: "getSize", proto: "()I", handler: font_family_size },MethodSpec { name: "getFont", proto: "(I)Landroid/graphics/fonts/Font;", handler: font_family_font },] },
FrameworkClassSpec { descriptor: "Landroid/graphics/Typeface$CustomFallbackBuilder;", superclass: Some("Ljava/lang/Object;"), interfaces: &[], modifiers: ACC_PUBLIC | ACC_FINAL, new_instance: None, enum_constants: &[], static_fields: &[], instance_fields: &[], methods: &[MethodSpec { name: "<init>", proto: "(Landroid/graphics/fonts/FontFamily;)V", handler: keep_argument },MethodSpec { name: "setStyle", proto: "(Landroid/graphics/fonts/FontStyle;)Landroid/graphics/Typeface$CustomFallbackBuilder;", handler: fallback_set_style },MethodSpec { name: "build", proto: "()Landroid/graphics/Typeface;", handler: fallback_build },] },
FrameworkClassSpec {
    descriptor: "Landroid/graphics/Typeface;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[
        StaticFieldSpec {
            name: "DEFAULT",
            type_descriptor: "Landroid/graphics/Typeface;",
            value: StaticFieldValue::Dynamic(default_ref),
        },
        StaticFieldSpec {
            name: "DEFAULT_BOLD",
            type_descriptor: "Landroid/graphics/Typeface;",
            value: StaticFieldValue::Dynamic(default_bold_ref),
        },
        StaticFieldSpec {
            name: "SANS_SERIF",
            type_descriptor: "Landroid/graphics/Typeface;",
            value: StaticFieldValue::Dynamic(default_ref),
        },
        StaticFieldSpec {
            name: "SERIF",
            type_descriptor: "Landroid/graphics/Typeface;",
            value: StaticFieldValue::Dynamic(serif_ref),
        },
        StaticFieldSpec {
            name: "MONOSPACE",
            type_descriptor: "Landroid/graphics/Typeface;",
            value: StaticFieldValue::Dynamic(monospace_ref),
        },
    ],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "defaultFromStyle",
            proto: "(I)Landroid/graphics/Typeface;",
            handler: default_from_style,
        },
        MethodSpec {
            name: "create",
            proto: "(Ljava/lang/String;I)Landroid/graphics/Typeface;",
            handler: create_from_family,
        },
        MethodSpec {
            name: "create",
            proto: "(Landroid/graphics/Typeface;IZ)Landroid/graphics/Typeface;",
            handler: create_from_typeface,
        },
        MethodSpec {
            name: "createFromAsset",
            proto:
                "(Landroid/content/res/AssetManager;Ljava/lang/String;)Landroid/graphics/Typeface;",
            handler: create_from_asset,
        },
    ],
}];

fn default_ref(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Landroid/graphics/Typeface;:family/sans-serif:style/0",
    )))
}

fn default_bold_ref(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Landroid/graphics/Typeface;:family/sans-serif:style/1",
    )))
}

fn serif_ref(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Landroid/graphics/Typeface;:family/serif:style/0",
    )))
}

fn monospace_ref(_: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Landroid/graphics/Typeface;:family/monospace:style/0",
    )))
}

// cite: frameworks-base Typeface.java#defaultFromStyle
fn default_from_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(style)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Landroid/graphics/Typeface;:family/sans-serif:style/{style}"
        )),
    ))))
}

// cite: frameworks-base Typeface.java#create
fn create_from_family(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::String(family), DexValue::Int(style)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Landroid/graphics/Typeface;:family/{family}:style/{style}"
        )),
    ))))
}

// cite: frameworks-base Typeface.java#createFromAsset
fn create_from_asset(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([mgr, path_arg]) = call.args() else {
        return Ok(None);
    };
    if matches!(mgr, DexValue::Null) || matches!(path_arg, DexValue::Null) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some(path) = call.vm().string_text(path_arg) else {
        return Ok(None);
    };
    let normalized = format!("assets/{}", path.trim_start_matches('/'));
    if let Some(apk) = call.vm().cached_apk() {
        if apk.read_optional_file(&normalized)?.is_none() {
            let ex = call.alloc_object("Ljava/lang/RuntimeException;");
            let detail_field = crate::dex::DexFieldId {
                class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                name: "detailMessage".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
            };
            call.vm().write_stored_instance_field(
                &ex,
                &detail_field,
                DexValue::String(Rc::from(format!("Font asset not found {path}"))),
            );
            return Ok(Some(DexExecutionResult::Throw(ex)));
        }
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!("Landroid/graphics/Typeface;:asset/{path}:style/0")),
    ))))
}

// cite: frameworks-base Typeface.java#create
fn create_from_typeface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([base, DexValue::Int(weight), DexValue::Int(italic)]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(base) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Landroid/graphics/Typeface;:base/{}:weight/{weight}:italic/{}",
            call.value_identity_key(base),
            i32::from(*italic != 0)
        )),
    ))))
}

fn font_field(name: &str, type_descriptor: &str) -> crate::dex::DexFieldId {
    crate::dex::DexFieldId {
        class_descriptor: "Landroid/graphics/fonts/Font;".to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

fn copy_style(call: &FrameworkCall<'_>, from: &DexValue, to: &DexValue) -> Option<()> {
    for name in ["mWeight", "mSlant"] {
        let field = font_field(name, "I");
        call.write_field(to, &field, call.read_field(from, &field)?);
    }
    Some(())
}

fn font_builder_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, _resources, resource_id @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        builder,
        &font_field("mResourceId", "I"),
        resource_id.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Font.java#build, analyzeStyle
fn font_builder_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder]) = call.args() else {
        return Ok(None);
    };
    let Some(DexValue::Int(resource_id)) =
        call.read_field(builder, &font_field("mResourceId", "I"))
    else {
        return Ok(None);
    };
    let Some((path, bytes)) = call.vm().read_raw_resource_with_path(resource_id)? else {
        return Ok(None);
    };
    let ttc_index = match call.read_field(builder, &font_field("mTtcIndex", "I")) {
        Some(DexValue::Int(index)) => usize::try_from(index).ok(),
        _ => None,
    };
    let Some(typeface) = skia_safe::FontMgr::new().new_from_data(&bytes, ttc_index) else {
        return Ok(None);
    };
    let style = typeface.font_style();
    let italic = style.slant() != skia_safe::font_style::Slant::Upright;
    let font = call.alloc_object("Landroid/graphics/fonts/Font;");
    call.write_field(
        &font,
        &font_field("mPath", "Ljava/lang/String;"),
        DexValue::String(Rc::from(path)),
    );
    call.write_field(
        &font,
        &font_field("mWeight", "I"),
        DexValue::Int(*style.weight()),
    );
    call.write_field(
        &font,
        &font_field("mSlant", "I"),
        DexValue::Int(i32::from(italic)),
    );
    for name in ["mWeight", "mSlant"] {
        let field = font_field(name, "I");
        if let Some(value) = call.read_field(builder, &field) {
            call.write_field(&font, &field, value);
        }
    }
    Ok(Some(DexExecutionResult::Value(font)))
}

fn font_get_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([font]) = call.args() else {
        return Ok(None);
    };
    let style = call.alloc_object("Landroid/graphics/fonts/FontStyle;");
    Ok(copy_style(call, font, &style).map(|()| DexExecutionResult::Value(style)))
}

fn keep_argument(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, argument]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        builder,
        &font_field("mSource", "Ljava/lang/Object;"),
        argument.clone(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn set_int(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some([builder, value @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(builder, &font_field(name, "I"), value.clone());
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn font_set_weight(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_int(call, "mWeight")
}

fn font_set_slant(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_int(call, "mSlant")
}

fn font_set_ttc_index(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    set_int(call, "mTtcIndex")
}

// variation axes are not applied, so only their absence is accepted
fn font_set_variations(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, settings]) = call.args() else {
        return Ok(None);
    };
    let empty = match settings {
        DexValue::Null | DexValue::Int(0) => true,
        DexValue::String(settings) => settings.is_empty(),
        _ => false,
    };
    Ok(empty.then(|| DexExecutionResult::Value(builder.clone())))
}

fn font_style_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([style, weight @ DexValue::Int(_), slant @ DexValue::Int(_)]) = call.args() else {
        return Ok(None);
    };
    call.write_field(style, &font_field("mWeight", "I"), weight.clone());
    call.write_field(style, &font_field("mSlant", "I"), slant.clone());
    Ok(Some(DexExecutionResult::Void))
}

fn read_int(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some([style]) = call.args() else {
        return Ok(None);
    };
    Ok(match call.read_field(style, &font_field(name, "I")) {
        Some(DexValue::Int(value)) => Some(DexExecutionResult::Int(value)),
        _ => None,
    })
}

fn font_style_weight(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_int(call, "mWeight")
}

fn font_style_slant(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_int(call, "mSlant")
}

const FONTS_FIELD: (&str, &str) = ("mFonts", "[Landroid/graphics/fonts/Font;");

fn fonts_of(call: &FrameworkCall<'_>, holder: &DexValue) -> Option<Vec<DexValue>> {
    let array = call.read_field(holder, &font_field(FONTS_FIELD.0, FONTS_FIELD.1))?;
    call.vm().array_to_vec(&array)
}

fn write_fonts(call: &FrameworkCall<'_>, holder: &DexValue, fonts: Vec<DexValue>) {
    let array = call.alloc_filled_array(FONTS_FIELD.1, fonts);
    call.write_field(holder, &font_field(FONTS_FIELD.0, FONTS_FIELD.1), array);
}

fn font_family_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, font]) = call.args() else {
        return Ok(None);
    };
    write_fonts(call, builder, vec![font.clone()]);
    Ok(Some(DexExecutionResult::Void))
}

fn font_family_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, font]) = call.args() else {
        return Ok(None);
    };
    let Some(mut fonts) = fonts_of(call, builder) else {
        return Ok(None);
    };
    fonts.push(font.clone());
    write_fonts(call, builder, fonts);
    Ok(Some(DexExecutionResult::Value(builder.clone())))
}

fn font_family_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder]) = call.args() else {
        return Ok(None);
    };
    let Some(fonts) = fonts_of(call, builder) else {
        return Ok(None);
    };
    let family = call.alloc_object("Landroid/graphics/fonts/FontFamily;");
    write_fonts(call, &family, fonts);
    Ok(Some(DexExecutionResult::Value(family)))
}

fn font_family_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([family]) = call.args() else {
        return Ok(None);
    };
    Ok(fonts_of(call, family)
        .and_then(|fonts| i32::try_from(fonts.len()).ok())
        .map(DexExecutionResult::Int))
}

fn font_family_font(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([family, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    Ok(fonts_of(call, family)
        .and_then(|fonts| fonts.get(usize::try_from(*index).ok()?).cloned())
        .map(DexExecutionResult::Value))
}

fn fallback_set_style(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder, style]) = call.args() else {
        return Ok(None);
    };
    Ok(copy_style(call, style, builder).map(|()| DexExecutionResult::Value(builder.clone())))
}

// cite: frameworks-base Typeface.java#build, BOLD, ITALIC
fn fallback_build(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([builder]) = call.args() else {
        return Ok(None);
    };
    let style_of = |value: &DexValue| {
        (
            call.read_field(value, &font_field("mWeight", "I")),
            call.read_field(value, &font_field("mSlant", "I")),
        )
    };
    let Some(fonts) = call
        .read_field(builder, &font_field("mSource", "Ljava/lang/Object;"))
        .and_then(|family| fonts_of(call, &family))
    else {
        return Ok(None);
    };
    let wanted = style_of(builder);
    let Some(font) = fonts
        .iter()
        .find(|font| style_of(font) == wanted)
        .or_else(|| fonts.first())
        .cloned()
    else {
        return Ok(None);
    };
    let Some(DexValue::String(path)) =
        call.read_field(&font, &font_field("mPath", "Ljava/lang/String;"))
    else {
        return Ok(None);
    };
    let styled = if call
        .read_field(builder, &font_field("mWeight", "I"))
        .is_some()
    {
        builder
    } else {
        &font
    };
    let (Some(DexValue::Int(weight)), Some(DexValue::Int(italic))) = (
        call.read_field(styled, &font_field("mWeight", "I")),
        call.read_field(styled, &font_field("mSlant", "I")),
    ) else {
        return Ok(None);
    };
    let style = i32::from(weight >= 600) | (italic << 1);
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Landroid/graphics/Typeface;:resource/{path}:style/{style}"
        )),
    ))))
}
