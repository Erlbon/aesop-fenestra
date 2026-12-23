use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_PUBLIC,
};

// cite: frameworks-base Color.java#Color
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/graphics/Color;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base Color.java#argb
        MethodSpec {
            name: "argb",
            proto: "(IIII)I",
            handler: argb,
        },
        // cite: frameworks-base Color.java#rgb
        MethodSpec {
            name: "rgb",
            proto: "(III)I",
            handler: rgb,
        },
        // cite: frameworks-base Color.java#parseColor, sColorNameMap
        MethodSpec {
            name: "parseColor",
            proto: "(Ljava/lang/String;)I",
            handler: parse_color,
        },
        // cite: frameworks-base Color.java#alpha
        MethodSpec {
            name: "alpha",
            proto: "(I)I",
            handler: alpha,
        },
        // cite: frameworks-base Color.java#red
        MethodSpec {
            name: "red",
            proto: "(I)I",
            handler: red,
        },
        // cite: frameworks-base Color.java#green
        MethodSpec {
            name: "green",
            proto: "(I)I",
            handler: green,
        },
        // cite: frameworks-base Color.java#blue
        MethodSpec {
            name: "blue",
            proto: "(I)I",
            handler: blue,
        },
        // cite: frameworks-base Color.java#colorToHSV, RGBToHSV
        MethodSpec {
            name: "colorToHSV",
            proto: "(I[F)V",
            handler: color_to_hsv,
        },
    ],
}];

// cite: frameworks-base Color.java#sColorNameMap
const COLOR_NAMES: &[(&str, u32)] = &[
    ("black", 0xFF000000),
    ("darkgray", 0xFF444444),
    ("gray", 0xFF888888),
    ("lightgray", 0xFFCCCCCC),
    ("white", 0xFFFFFFFF),
    ("red", 0xFFFF0000),
    ("green", 0xFF00FF00),
    ("blue", 0xFF0000FF),
    ("yellow", 0xFFFFFF00),
    ("cyan", 0xFF00FFFF),
    ("magenta", 0xFFFF00FF),
    ("aqua", 0xFF00FFFF),
    ("fuchsia", 0xFFFF00FF),
    ("darkgrey", 0xFF444444),
    ("grey", 0xFF888888),
    ("lightgrey", 0xFFCCCCCC),
    ("lime", 0xFF00FF00),
    ("maroon", 0xFF800000),
    ("navy", 0xFF000080),
    ("olive", 0xFF808000),
    ("purple", 0xFF800080),
    ("silver", 0xFFC0C0C0),
    ("teal", 0xFF008080),
];

// cite: frameworks-base Color.java#parseColor
fn parse_color_text(text: &str) -> Option<i32> {
    if let Some(digits) = text.strip_prefix('#') {
        let color = i64::from_str_radix(digits, 16).ok()?;
        return match text.len() {
            7 => Some((color | 0xFF00_0000) as i32),
            9 => Some(color as i32),
            _ => None,
        };
    }
    let name = text.to_lowercase();
    COLOR_NAMES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, color)| *color as i32)
}

fn parse_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(text) = call.arg(0).and_then(|value| call.vm().string_text(value)) else {
        return Ok(None);
    };
    Ok(Some(match parse_color_text(&text) {
        Some(color) => DexExecutionResult::Int(color),
        None => DexExecutionResult::Throw(call.vm().allocate_generated_exception(
            DexGeneratedException {
                class_descriptor: "Ljava/lang/IllegalArgumentException;".to_owned(),
                detail_message: Some("Unknown color".to_owned()),
            },
        )),
    }))
}

// cite: frameworks-base Color.java#colorToHSV, RGBToHSV
fn color_to_hsv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(color), hsv]) = call.args() else {
        return Ok(None);
    };
    let color = *color;
    let hsv = hsv.clone();
    if matches!(hsv, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(length) = call.vm().array_len(&hsv) else {
        return Ok(None);
    };
    if length < 3 {
        let exception = call.alloc_object("Ljava/lang/RuntimeException;");
        call.vm().write_stored_instance_field(
            &exception,
            &DexFieldId {
                class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                type_descriptor: "Ljava/lang/String;".to_owned(),
                name: "detailMessage".to_owned(),
            },
            DexValue::String(std::rc::Rc::from("3 components required for hsv")),
        );
        return Ok(Some(DexExecutionResult::Throw(exception)));
    }
    let components = rgb_to_hsv((color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff);
    for (index, component) in components.into_iter().enumerate() {
        if !call.vm().array_set(&hsv, index, DexValue::Float(component)) {
            return Ok(None);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: skia SkColor.cpp#SkRGBToHSV
fn rgb_to_hsv(red: i32, green: i32, blue: i32) -> [f32; 3] {
    let min = red.min(green).min(blue);
    let max = red.max(green).max(blue);
    let delta = max - min;
    let value = max as f32 / 255.0;
    if delta == 0 {
        return [0.0, 0.0, value];
    }
    let saturation = delta as f32 / max as f32;
    let mut hue = if red == max {
        (green - blue) as f32 / delta as f32
    } else if green == max {
        2.0 + (blue - red) as f32 / delta as f32
    } else {
        4.0 + (red - green) as f32 / delta as f32
    };
    hue *= 60.0;
    if hue < 0.0 {
        hue += 360.0;
    }
    [hue, saturation, value]
}

fn argb(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 4 {
        return Ok(None);
    }
    let (DexValue::Int(alpha), DexValue::Int(red), DexValue::Int(green), DexValue::Int(blue)) =
        (&args[0], &args[1], &args[2], &args[3])
    else {
        return Ok(None);
    };
    let color =
        ((alpha & 0xff) << 24) | ((red & 0xff) << 16) | ((green & 0xff) << 8) | (blue & 0xff);
    Ok(Some(DexExecutionResult::Int(color)))
}

fn rgb(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 {
        return Ok(None);
    }
    let (DexValue::Int(red), DexValue::Int(green), DexValue::Int(blue)) =
        (&args[0], &args[1], &args[2])
    else {
        return Ok(None);
    };
    let color = (0xff_i32 << 24) | ((red & 0xff) << 16) | ((green & 0xff) << 8) | (blue & 0xff);
    Ok(Some(DexExecutionResult::Int(color)))
}

fn alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int((*color as u32 >> 24) as i32)))
}

fn red(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int((*color >> 16) & 0xff)))
}

fn green(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int((*color >> 8) & 0xff)))
}

fn blue(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(*color & 0xff)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base Color.java#parseColor
    #[test]
    fn parses_hex_and_named_colors_aosp_color_parse_color() {
        assert_eq!(parse_color_text("#102030"), Some(0xFF102030_u32 as i32));
        assert_eq!(parse_color_text("#80102030"), Some(0x80102030_u32 as i32));
        assert_eq!(parse_color_text("Teal"), Some(0xFF008080_u32 as i32));
        assert_eq!(parse_color_text("#123"), None);
        assert_eq!(parse_color_text("nope"), None);
    }
}
