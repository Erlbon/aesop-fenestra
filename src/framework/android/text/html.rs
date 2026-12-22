use super::html_converter;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base Html.java#Html, fromHtml
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/text/Html;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "fromHtml",
            proto: "(Ljava/lang/String;)Landroid/text/Spanned;",
            handler: from_html,
        },
        MethodSpec {
            name: "fromHtml",
            proto: "(Ljava/lang/String;I)Landroid/text/Spanned;",
            handler: from_html,
        },
        MethodSpec {
            name: "fromHtml",
            proto: "(Ljava/lang/String;ILandroid/text/Html$ImageGetter;Landroid/text/Html$TagHandler;)Landroid/text/Spanned;",
            handler: from_html_with_callbacks,
        },
    ],
}];

// cite: frameworks-base Html.java#fromHtml, ImageGetter, TagHandler
fn from_html_with_callbacks(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::String(html), DexValue::Int(flags), image_getter, tag_handler]) =
        call.args()
    else {
        return Ok(None);
    };
    let is_null = |value: &DexValue| matches!(value, DexValue::Null | DexValue::Int(0));
    if !is_null(image_getter) {
        return Ok(None);
    }
    if is_null(tag_handler) {
        return from_html(call);
    }
    html_converter::from_html_with_handlers(call, html, *flags, tag_handler)
        .map(|builder| Some(DexExecutionResult::Value(builder)))
}

// cite: frameworks-base Html.java#fromHtml
fn from_html(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let html = match args.first() {
        Some(DexValue::String(value)) => value.as_ref(),
        Some(DexValue::Null) | None => "",
        _ => return Ok(None),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(
        std::rc::Rc::from(html_to_text(html)),
    ))))
}

fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                let mut tag = String::new();
                for tag_ch in chars.by_ref() {
                    if tag_ch == '>' {
                        break;
                    }
                    tag.push(tag_ch);
                }
                let is_closing = tag.starts_with('/');
                let name: String = tag
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .flat_map(char::to_lowercase)
                    .collect();
                match name.as_str() {
                    "br" | "p" | "div" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul"
                    | "ol" | "table" | "blockquote" => out.push('\n'),
                    "li" if !is_closing => out.push_str("\n• "),
                    _ => {}
                }
            }
            '&' => out.push_str(&read_html_entity(&mut chars)),
            _ => out.push(ch),
        }
    }

    let trimmed: Vec<&str> = out.lines().map(str::trim_end).collect();
    let mut result = String::with_capacity(out.len());
    let mut blank_run = 0;
    for line in trimmed {
        if line.is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        result.push_str(line);
        result.push('\n');
    }

    result.trim().to_owned()
}

pub(super) fn decode_html_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            out.push_str(&read_html_entity(&mut chars));
        } else {
            out.push(ch);
        }
    }
    out
}

fn read_html_entity(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut entity = String::new();
    while let Some(&next) = chars.peek() {
        if next == ';' {
            chars.next();
            break;
        }
        if entity.len() > 32 || next == '&' || next == '<' {
            break;
        }
        entity.push(next);
        chars.next();
    }
    decode_html_entity(&entity)
}

fn decode_html_entity(entity: &str) -> String {
    match entity {
        "amp" => "&".to_owned(),
        "lt" => "<".to_owned(),
        "gt" => ">".to_owned(),
        "quot" => "\"".to_owned(),
        "apos" | "#39" => "'".to_owned(),
        "nbsp" | "#160" => " ".to_owned(),
        other => {
            if let Some(rest) = other.strip_prefix('#') {
                let code = if let Some(hex) = rest.strip_prefix(['x', 'X']) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    rest.parse::<u32>().ok()
                };
                if let Some(ch) = code.and_then(char::from_u32) {
                    return ch.to_string();
                }
            }
            format!("&{other};")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::html_to_text;

    #[test]
    fn html_to_text_decodes_entities_and_breaks_blocks() {
        let rendered = html_to_text(
            "<h1>Title</h1><p>First &amp; second.</p>line<br>next<ul><li>one</li><li>two</li></ul>",
        );

        assert_eq!(
            rendered,
            "Title\n\nFirst & second.\nline\nnext\n\n• one\n• two"
        );
    }

    #[test]
    fn html_to_text_decodes_numeric_entities() {
        assert_eq!(html_to_text("a&#8226;b&#x2022;c"), "a•b•c");
    }

    #[test]
    fn html_to_text_preserves_unknown_entities_verbatim() {
        assert_eq!(html_to_text("x&unknownentity;y"), "x&unknownentity;y");
    }
}
