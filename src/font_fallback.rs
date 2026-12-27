use std::cell::RefCell;

use skia_safe::{Canvas, Font, FontMgr, FontStyle, Paint, Point, Typeface};

use crate::fxhash::FxHashMap;

const ZERO_WIDTH_JOINER: char = '\u{200d}';
const TEXT_PRESENTATION: char = '\u{fe0e}';
const EMOJI_PRESENTATION: char = '\u{fe0f}';
const ANY_EMOJI: char = '\u{1f600}';

// cite: frameworks-base UpdatableFontDir.java#NotoColorEmoji
const ANDROID_EMOJI_FAMILY: &str = "Noto Color Emoji";

thread_local! {
    static FALLBACK_TYPEFACES: RefCell<FxHashMap<(char, i32), Option<Typeface>>> =
        RefCell::new(FxHashMap::default());
}

pub(crate) fn draw_text(canvas: &Canvas, text: &str, origin: Point, font: &Font, paint: &Paint) {
    let mut x = origin.x;
    for (run, run_font) in font_runs(text, font) {
        canvas.draw_str(&run, Point::new(x, origin.y), &run_font, paint);
        x += run_font.measure_str(&run, None).0;
    }
}

pub(crate) fn text_width(text: &str, font: &Font) -> f32 {
    font_runs(text, font)
        .iter()
        .map(|(run, run_font)| run_font.measure_str(run, None).0)
        .sum()
}

// cite: frameworks-base Paint.java#hasGlyph
pub(crate) fn has_glyph(character: char, font: &Font) -> bool {
    covers(&font.typeface(), character) || fallback_typeface(character, font).is_some()
}

// cite: frameworks-base SystemFonts.java#pushFamilyToFallback
fn font_runs(text: &str, font: &Font) -> Vec<(String, Font)> {
    if text.is_ascii() {
        return vec![(text.to_owned(), font.clone())];
    }
    let primary = font.typeface();
    let mut runs: Vec<(String, Font)> = Vec::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        // cite: frameworks-base Emoji.java#ZERO_WIDTH_JOINER, VARIATION_SELECTOR_16
        if matches!(
            character,
            ZERO_WIDTH_JOINER | TEXT_PRESENTATION | EMOJI_PRESENTATION
        ) {
            continue;
        }
        let emoji = (characters.peek() == Some(&EMOJI_PRESENTATION))
            .then(|| fallback_typeface(ANY_EMOJI, font))
            .flatten()
            .filter(|typeface| covers(typeface, character));
        let typeface = emoji
            .or_else(|| covers(&primary, character).then(|| primary.clone()))
            .or_else(|| fallback_typeface(character, font))
            .unwrap_or_else(|| primary.clone());
        match runs.last_mut() {
            Some((run, run_font)) if run_font.typeface().unique_id() == typeface.unique_id() => {
                run.push(character);
            }
            _ => {
                let mut run_font = font.clone();
                if typeface.unique_id() != primary.unique_id() {
                    run_font.set_typeface(typeface);
                    run_font.set_embolden(false);
                }
                runs.push((character.to_string(), run_font));
            }
        }
    }
    runs
}

fn fallback_typeface(character: char, font: &Font) -> Option<Typeface> {
    let style = font.typeface().font_style();
    let key = (character, *style.weight());
    FALLBACK_TYPEFACES.with_borrow_mut(|typefaces| {
        if let Some(known) = typefaces.get(&key) {
            return known.clone();
        }
        let found = matching_typeface(ANDROID_EMOJI_FAMILY, character, style).map(|typeface| {
            typefaces
                .values()
                .flatten()
                .find(|known| {
                    known.family_name() == typeface.family_name()
                        && known.font_style() == typeface.font_style()
                })
                .cloned()
                .unwrap_or(typeface)
        });
        typefaces.insert(key, found.clone());
        found
    })
}

fn matching_typeface(
    preferred_family: &str,
    character: char,
    style: FontStyle,
) -> Option<Typeface> {
    let fonts = FontMgr::default();
    fonts
        .match_family_style(preferred_family, style)
        .filter(|typeface| covers(typeface, character))
        .or_else(|| {
            fonts
                .match_family_style_character("", style, &[], character as i32)
                .filter(|typeface| covers(typeface, character))
        })
}

fn covers(typeface: &Typeface, character: char) -> bool {
    typeface.unichar_to_glyph(character as i32) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_font() -> Font {
        let typeface = FontMgr::default()
            .match_family_style("Arial", FontStyle::normal())
            .expect("main font");
        Font::new(typeface, 32.0)
    }

    // cite: frameworks-base SystemFonts.java#pushFamilyToFallback
    #[test]
    fn a_character_the_main_font_lacks_comes_from_another_font() {
        let font = main_font();
        let runs = font_runs("log\u{2082} x", &font);

        assert_eq!(
            runs.iter().map(|(run, _)| run.as_str()).collect::<Vec<_>>(),
            ["log", "\u{2082}", " x"]
        );
        assert!(covers(&runs[1].1.typeface(), '\u{2082}'));
        assert_eq!(
            runs[0].1.typeface().unique_id(),
            runs[2].1.typeface().unique_id()
        );
        assert_eq!(
            text_width("log\u{2082} x", &font),
            runs.iter()
                .map(|(run, font)| font.measure_str(run, None).0)
                .sum::<f32>()
        );
        assert!(has_glyph('\u{2082}', &font));
    }

    // cite: frameworks-base Emoji.java#VARIATION_SELECTOR_16, ZERO_WIDTH_JOINER
    #[test]
    fn emoji_share_one_font_and_keep_their_own_colors() {
        let font = main_font();
        let runs = font_runs("\u{2764}\u{fe0f}\u{200d}\u{1f600}", &font);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].0, "\u{2764}\u{1f600}");

        let mut surface = skia_safe::surfaces::raster_n32_premul((40, 40)).expect("surface");
        surface.canvas().clear(skia_safe::Color::WHITE);
        draw_text(
            surface.canvas(),
            "\u{2764}\u{fe0f}",
            Point::new(0.0, 30.0),
            &font,
            &Paint::default(),
        );
        let pixels = surface.peek_pixels().expect("pixels");
        let red = (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .map(|point| pixels.get_color(point))
            .any(|color| color.r() > 180 && color.g() < 100);
        assert!(red);
    }

    // cite: frameworks-base SystemFonts.java#pushFamilyToFallback
    #[test]
    fn an_installed_preferred_font_comes_before_the_one_the_host_suggests() {
        let family = |preferred: &str| {
            matching_typeface(preferred, '\u{2764}', FontStyle::normal())
                .expect("a font with a heart")
                .family_name()
        };
        let suggested = family("A font that is not installed");

        assert_ne!(suggested, "Segoe UI Symbol");
        assert_eq!(family("Segoe UI Symbol"), "Segoe UI Symbol");
        assert_eq!(family("Courier New"), suggested);
    }
}
