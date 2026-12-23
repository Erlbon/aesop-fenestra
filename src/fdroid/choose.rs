use serde_json::Value;

pub(super) const DEFAULT_LOCALE: &str = "en-US";

pub(super) fn language(locale: &str) -> String {
    locale
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(super) fn localized<'a>(texts: &'a Value, locale: &str) -> Option<&'a Value> {
    let texts = texts.as_object()?;
    let in_language = |wanted: &str| {
        texts
            .iter()
            .find(|(tag, _)| language(tag) == wanted)
            .map(|(_, text)| text)
    };
    let wanted = language(locale);
    texts
        .get(locale)
        .or_else(|| in_language(&wanted))
        .or_else(|| in_language("no").filter(|_| wanted == "nb"))
        .or_else(|| texts.get(DEFAULT_LOCALE))
        .or_else(|| in_language("en"))
        .or_else(|| texts.values().next())
}

pub(super) fn localized_text<'a>(texts: &'a Value, locale: &str) -> Option<&'a str> {
    localized(texts, locale)?.as_str()
}
