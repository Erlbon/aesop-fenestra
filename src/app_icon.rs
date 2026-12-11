use std::collections::HashMap;
use std::path::Path;

use skia_safe::{
    canvas::SrcRectConstraint, surfaces, AlphaType, Color, ColorType, Data, EncodedImageFormat,
    FilterMode, Image, ImageInfo, MipmapMode, Paint, PaintCap, PaintJoin, PaintStyle,
    Path as SkPath, PathFillType, Rect, SamplingOptions, Surface,
};

use crate::binary_xml::{self, XmlEvent, XmlStartElement, XmlValue};
use crate::error::{Result, WinedroidError};
use crate::package_info::{self, ApkMetadata};
use crate::resource_table::{
    ResourceFile, ResourcePrimitive, ResourceResolutionConfig, ResourceTable,
};

pub const DEFAULT_ICON_PIXELS: u32 = 192;
const MIN_ICON_PIXELS: u32 = 16;
const MAX_ICON_PIXELS: u32 = 1024;
const ADAPTIVE_LAYER_DP: f32 = 108.0;
const ADAPTIVE_VISIBLE_DP: f32 = 72.0;
const MAX_REFERENCE_DEPTH: usize = 8;

pub struct LauncherIcon {
    image: Image,
    pixels: u32,
}

impl LauncherIcon {
    #[cfg(test)]
    pub fn pixels(&self) -> u32 {
        self.pixels
    }

    pub fn encode_png(&self) -> Result<Vec<u8>> {
        let encoded = self
            .image
            .encode(None, EncodedImageFormat::PNG, 100)
            .ok_or_else(|| WinedroidError::new("failed to encode the launcher icon as PNG"))?;

        Ok(encoded.as_bytes().to_vec())
    }

    pub fn rgba(&self) -> Result<Vec<u8>> {
        let size = self.pixels as usize;
        let info = ImageInfo::new(
            (self.pixels as i32, self.pixels as i32),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            None,
        );
        let mut bytes = vec![0u8; size * size * 4];
        if !self.image.read_pixels(
            &info,
            &mut bytes,
            size * 4,
            (0, 0),
            skia_safe::image::CachingHint::Disallow,
        ) {
            return Err(WinedroidError::new(
                "failed to read the launcher icon pixels",
            ));
        }

        Ok(bytes)
    }
}

pub fn render_launcher_icon(apk_path: &Path, pixels: u32) -> Result<LauncherIcon> {
    if !(MIN_ICON_PIXELS..=MAX_ICON_PIXELS).contains(&pixels) {
        return Err(WinedroidError::new(format!(
            "icon size must be from {MIN_ICON_PIXELS} to {MAX_ICON_PIXELS} pixels, got {pixels}"
        )));
    }

    let metadata = package_info::read_apk_metadata(apk_path)?;
    let icon_id = launcher_icon_id(&metadata)
        .ok_or_else(|| WinedroidError::new("the app declares no launcher icon"))?;
    let table = metadata
        .resources
        .as_ref()
        .ok_or_else(|| WinedroidError::new("the app has no resources.arsc for its icon"))?;
    let mut archive = crate::apk::ApkArchive::open(apk_path)?;
    let mut renderer = IconRenderer::new(table, &mut archive)?;

    renderer.render(icon_id, pixels)
}

fn launcher_icon_id(metadata: &ApkMetadata) -> Option<u32> {
    // cite: frameworks-base PackageParser.java#parseActivity, parseBaseApplication
    let manifest = &metadata.manifest;
    manifest
        .launchable_activities()
        .first()
        .and_then(|name| manifest.activity(name))
        .and_then(|activity| activity.icon)
        .or(manifest.application_icon)
}

#[derive(Debug, Clone, PartialEq)]
struct Node {
    name: String,
    element: XmlStartElement,
    children: Vec<Node>,
}

fn parse_tree(events: &[XmlEvent]) -> Result<Node> {
    let mut index = 0;
    let node = parse_node(events, &mut index)?;
    node.ok_or_else(|| WinedroidError::new("drawable XML has no root element"))
}

fn parse_node(events: &[XmlEvent], index: &mut usize) -> Result<Option<Node>> {
    while *index < events.len() {
        let event = &events[*index];
        *index += 1;
        let XmlEvent::Start(element) = event else {
            continue;
        };
        let mut node = Node {
            name: binary_xml::local_name(&element.name).to_owned(),
            element: element.clone(),
            children: Vec::new(),
        };
        loop {
            match events.get(*index) {
                Some(XmlEvent::End(_)) => {
                    *index += 1;
                    return Ok(Some(node));
                }
                Some(XmlEvent::Start(_)) => {
                    if let Some(child) = parse_node(events, index)? {
                        node.children.push(child);
                    }
                }
                None => {
                    return Err(WinedroidError::new("drawable XML ends inside an element"));
                }
            }
        }
    }

    Ok(None)
}

fn attribute<'a>(node: &'a Node, name: &str) -> Option<&'a XmlValue> {
    node.element
        .attributes
        .iter()
        .find(|attribute| attribute.name == name)
        .map(|attribute| &attribute.value)
}

fn float_attribute(node: &Node, name: &str) -> Option<f32> {
    match attribute(node, name)? {
        XmlValue::Float(bits) => Some(f32::from_bits(*bits)),
        XmlValue::Integer(value) => Some(*value as f32),
        _ => None,
    }
}

fn enum_attribute(node: &Node, name: &str) -> Option<i64> {
    match attribute(node, name)? {
        XmlValue::Integer(value) => Some(i64::from(*value)),
        XmlValue::Hex(value) => Some(i64::from(*value)),
        XmlValue::Unknown { data, .. } => Some(i64::from(*data)),
        _ => None,
    }
}

fn string_attribute<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    match attribute(node, name)? {
        XmlValue::String(value) => Some(value),
        _ => None,
    }
}

struct IconRenderer<'a> {
    table: &'a ResourceTable,
    files_by_id: HashMap<u32, Vec<ResourceFile>>,
    archive: &'a mut crate::apk::ApkArchive,
    notes: Vec<String>,
}

impl<'a> IconRenderer<'a> {
    fn new(table: &'a ResourceTable, archive: &'a mut crate::apk::ApkArchive) -> Result<Self> {
        let mut files_by_id: HashMap<u32, Vec<ResourceFile>> = HashMap::new();
        for file in table.resource_file_index()? {
            files_by_id.entry(file.resource_id).or_default().push(file);
        }

        Ok(Self {
            table,
            files_by_id,
            archive,
            notes: Vec::new(),
        })
    }

    fn render(&mut self, icon_id: u32, pixels: u32) -> Result<LauncherIcon> {
        let mut surface = surfaces::raster_n32_premul((pixels as i32, pixels as i32))
            .ok_or_else(|| WinedroidError::new("failed to create an icon surface"))?;
        let full = Rect::from_xywh(0.0, 0.0, pixels as f32, pixels as f32);
        self.draw_icon_resource(&mut surface, icon_id, &full, 0)?;
        for note in &self.notes {
            eprintln!("icon: {note}");
        }

        Ok(LauncherIcon {
            image: surface.image_snapshot(),
            pixels,
        })
    }

    fn draw_icon_resource(
        &mut self,
        surface: &mut Surface,
        id: u32,
        rect: &Rect,
        depth: usize,
    ) -> Result<()> {
        if depth > MAX_REFERENCE_DEPTH {
            return Err(WinedroidError::new(format!(
                "icon resource 0x{id:08x} refers to itself or nests too deeply"
            )));
        }

        match self.choose_source(id, depth)? {
            Source::Color(color) => {
                let mut paint = Paint::default();
                paint.set_color(Color::new(color));
                surface.canvas().draw_rect(rect, &paint);
                Ok(())
            }
            Source::Raster(path) => {
                let bytes = self.archive.read_required_file(&path)?;
                self.draw_raster(surface, &bytes, rect, &path)
            }
            Source::Xml(path) => {
                let bytes = self.archive.read_required_file(&path)?;
                let tree = parse_tree(&binary_xml::parse_binary_xml(&bytes)?)?;
                self.draw_xml(surface, &tree, rect, &path, depth)
            }
            Source::Redirect(next) => self.draw_icon_resource(surface, next, rect, depth + 1),
        }
    }

    fn choose_source(&self, id: u32, depth: usize) -> Result<Source> {
        if let Some(files) = self.files_by_id.get(&id) {
            if let Some(file) = best_file(files) {
                return Ok(if file.path.to_ascii_lowercase().ends_with(".xml") {
                    Source::Xml(file.path.clone())
                } else {
                    Source::Raster(file.path.clone())
                });
            }
        }

        let value = self
            .table
            .resolve_value_references_for_config(id, ResourceResolutionConfig::default())?
            .ok_or_else(|| {
                WinedroidError::new(format!("icon resource 0x{id:08x} was not found"))
            })?;
        match value.value {
            ResourcePrimitive::Color(color) => Ok(Source::Color(color)),
            ResourcePrimitive::Reference(next) if next != id && depth < MAX_REFERENCE_DEPTH => {
                Ok(Source::Redirect(next))
            }
            other => Err(WinedroidError::new(format!(
                "icon resource 0x{id:08x} is {other:?}, which is not a drawable"
            ))),
        }
    }

    fn draw_raster(
        &self,
        surface: &mut Surface,
        bytes: &[u8],
        rect: &Rect,
        path: &str,
    ) -> Result<()> {
        let image = decode_image(bytes, path)?;
        let source = Rect::from_xywh(0.0, 0.0, image.width() as f32, image.height() as f32);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        surface.canvas().draw_image_rect_with_sampling_options(
            &image,
            Some((&source, SrcRectConstraint::Strict)),
            rect,
            SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
            &paint,
        );

        Ok(())
    }

    fn draw_xml(
        &mut self,
        surface: &mut Surface,
        tree: &Node,
        rect: &Rect,
        path: &str,
        depth: usize,
    ) -> Result<()> {
        match tree.name.as_str() {
            "adaptive-icon" => self.draw_adaptive(surface, tree, rect, depth),
            "vector" => self.draw_vector(surface, tree, rect),
            other => Err(WinedroidError::new(format!(
                "icon drawable `{path}` is a <{other}> element, which is not supported"
            ))),
        }
    }

    // cite: frameworks-base AdaptiveIconDrawable.java#MASK_SIZE, DEFAULT_VIEW_PORT_SCALE, EXTRA_INSET_PERCENTAGE
    fn draw_adaptive(
        &mut self,
        surface: &mut Surface,
        tree: &Node,
        rect: &Rect,
        depth: usize,
    ) -> Result<()> {
        let scale = rect.width() / ADAPTIVE_VISIBLE_DP;
        let layer_size = ADAPTIVE_LAYER_DP * scale;
        let inset = (layer_size - rect.width()) / 2.0;
        let layer = Rect::from_xywh(
            rect.left() - inset,
            rect.top() - inset,
            layer_size,
            layer_size,
        );

        let canvas = surface.canvas();
        let save = canvas.save();
        let mask = SkPath::circle(
            (
                rect.left() + rect.width() / 2.0,
                rect.top() + rect.height() / 2.0,
            ),
            rect.width() / 2.0,
            None,
        );
        canvas.clip_path(&mask, None, true);

        for layer_name in ["background", "foreground"] {
            let Some(node) = tree.children.iter().find(|child| child.name == layer_name) else {
                continue;
            };
            self.draw_layer(surface, node, &layer, depth)?;
        }
        surface.canvas().restore_to_count(save);

        Ok(())
    }

    fn draw_layer(
        &mut self,
        surface: &mut Surface,
        node: &Node,
        layer: &Rect,
        depth: usize,
    ) -> Result<()> {
        match attribute(node, "drawable") {
            Some(XmlValue::Reference(id)) => {
                self.draw_icon_resource(surface, *id, layer, depth + 1)
            }
            Some(XmlValue::Color(color)) => {
                let mut paint = Paint::default();
                paint.set_color(Color::new(*color));
                surface.canvas().draw_rect(layer, &paint);
                Ok(())
            }
            _ => match node.children.iter().find(|child| child.name != "attr") {
                Some(inline) => self.draw_inline(surface, inline, layer, depth),
                None => {
                    self.notes.push(format!(
                        "adaptive layer <{}> has no drawable and was left out",
                        node.name
                    ));
                    Ok(())
                }
            },
        }
    }

    fn draw_inline(
        &mut self,
        surface: &mut Surface,
        node: &Node,
        layer: &Rect,
        depth: usize,
    ) -> Result<()> {
        self.draw_xml(surface, node, layer, "inline drawable", depth)
    }

    fn draw_vector(&mut self, surface: &mut Surface, tree: &Node, rect: &Rect) -> Result<()> {
        let viewport_width = float_attribute(tree, "viewportWidth").unwrap_or(0.0);
        let viewport_height = float_attribute(tree, "viewportHeight").unwrap_or(0.0);
        if viewport_width <= 0.0 || viewport_height <= 0.0 {
            return Err(WinedroidError::new(
                "vector drawable has no viewportWidth and viewportHeight",
            ));
        }

        let canvas = surface.canvas();
        let save = canvas.save();
        canvas.translate((rect.left(), rect.top()));
        canvas.scale((
            rect.width() / viewport_width,
            rect.height() / viewport_height,
        ));
        let mut notes = Vec::new();
        for child in &tree.children {
            self.draw_vector_node(surface.canvas(), child, &mut notes);
        }
        surface.canvas().restore_to_count(save);
        self.notes.extend(notes);

        Ok(())
    }

    fn draw_vector_node(&self, canvas: &skia_safe::Canvas, node: &Node, notes: &mut Vec<String>) {
        match node.name.as_str() {
            "group" => {
                let save = canvas.save();
                apply_group_transform(canvas, node);
                for child in &node.children {
                    self.draw_vector_node(canvas, child, notes);
                }
                canvas.restore_to_count(save);
            }
            "path" => self.draw_vector_path(canvas, node, notes),
            "clip-path" => match string_attribute(node, "pathData").and_then(SkPath::from_svg) {
                Some(path) => {
                    canvas.clip_path(&path, None, true);
                }
                None => notes.push("a clip-path has no usable pathData".to_owned()),
            },
            other => notes.push(format!("vector element <{other}> was left out")),
        }
    }

    // cite: frameworks-base VectorDrawable.java#VFullPath, VGroup
    fn draw_vector_path(&self, canvas: &skia_safe::Canvas, node: &Node, notes: &mut Vec<String>) {
        let Some(data) = string_attribute(node, "pathData") else {
            notes.push("a path has no pathData and was left out".to_owned());
            return;
        };
        let Some(mut path) = SkPath::from_svg(data) else {
            notes.push(format!("pathData `{data}` could not be parsed"));
            return;
        };
        if enum_attribute(node, "fillType") == Some(1) {
            path.set_fill_type(PathFillType::EvenOdd);
        }
        if node.children.iter().any(|child| child.name == "attr") {
            notes.push("a path with a gradient fill was left out".to_owned());
            return;
        }

        if let Some(color) = self.color_attribute(node, "fillColor", notes) {
            let alpha = float_attribute(node, "fillAlpha").unwrap_or(1.0);
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_style(PaintStyle::Fill);
            paint.set_color(with_alpha(color, alpha));
            canvas.draw_path(&path, &paint);
        }

        if let Some(color) = self.color_attribute(node, "strokeColor", notes) {
            let alpha = float_attribute(node, "strokeAlpha").unwrap_or(1.0);
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_style(PaintStyle::Stroke);
            paint.set_color(with_alpha(color, alpha));
            paint.set_stroke_width(float_attribute(node, "strokeWidth").unwrap_or(0.0));
            paint.set_stroke_cap(match enum_attribute(node, "strokeLineCap") {
                Some(1) => PaintCap::Round,
                Some(2) => PaintCap::Square,
                _ => PaintCap::Butt,
            });
            paint.set_stroke_join(match enum_attribute(node, "strokeLineJoin") {
                Some(1) => PaintJoin::Round,
                Some(2) => PaintJoin::Bevel,
                _ => PaintJoin::Miter,
            });
            paint.set_stroke_miter(float_attribute(node, "strokeMiterLimit").unwrap_or(4.0));
            canvas.draw_path(&path, &paint);
        }
    }

    fn color_attribute(&self, node: &Node, name: &str, notes: &mut Vec<String>) -> Option<u32> {
        match attribute(node, name)? {
            XmlValue::Color(color) => Some(*color),
            XmlValue::Reference(id) => match self
                .table
                .resolve_value_references_for_config(*id, ResourceResolutionConfig::default())
            {
                Ok(Some(value)) => match value.value {
                    ResourcePrimitive::Color(color) => Some(color),
                    other => {
                        notes.push(format!("{name} resolves to {other:?}, not a color"));
                        None
                    }
                },
                _ => {
                    notes.push(format!("{name} 0x{id:08x} could not be resolved"));
                    None
                }
            },
            other => {
                notes.push(format!("{name} is {other:?}, which is not supported"));
                None
            }
        }
    }
}

fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

fn decode_image(bytes: &[u8], path: &str) -> Result<Image> {
    if !is_webp(bytes) {
        return Image::from_encoded(Data::new_copy(bytes)).ok_or_else(|| {
            WinedroidError::new(format!("failed to decode the icon image `{path}`"))
        });
    }

    let failed = |error: &dyn std::fmt::Display| {
        WinedroidError::new(format!("failed to decode the WebP icon `{path}`: {error}"))
    };
    let mut decoder =
        image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| failed(&e))?;
    let (width, height) = decoder.dimensions();
    let has_alpha = decoder.has_alpha();
    let buffer_size = decoder
        .output_buffer_size()
        .ok_or_else(|| failed(&"the image is too large"))?;
    let mut decoded = vec![0u8; buffer_size];
    decoder.read_image(&mut decoded).map_err(|e| failed(&e))?;

    let rgba = if has_alpha {
        decoded
    } else {
        decoded
            .chunks_exact(3)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect()
    };
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );

    skia_safe::images::raster_from_data(&info, Data::new_copy(&rgba), width as usize * 4)
        .ok_or_else(|| failed(&"Skia refused the decoded pixels"))
}

enum Source {
    Color(u32),
    Raster(String),
    Xml(String),
    Redirect(u32),
}

fn with_alpha(color: u32, alpha: f32) -> Color {
    let base = (color >> 24) & 0xff;
    let combined = (base as f32 * alpha.clamp(0.0, 1.0)).round() as u32;

    Color::new((combined << 24) | (color & 0x00ff_ffff))
}

// cite: frameworks-base VectorDrawable.java#VGroup, updateLocalMatrix
fn apply_group_transform(canvas: &skia_safe::Canvas, node: &Node) {
    let pivot_x = float_attribute(node, "pivotX").unwrap_or(0.0);
    let pivot_y = float_attribute(node, "pivotY").unwrap_or(0.0);
    let translate_x = float_attribute(node, "translateX").unwrap_or(0.0);
    let translate_y = float_attribute(node, "translateY").unwrap_or(0.0);
    let rotation = float_attribute(node, "rotation").unwrap_or(0.0);
    let scale_x = float_attribute(node, "scaleX").unwrap_or(1.0);
    let scale_y = float_attribute(node, "scaleY").unwrap_or(1.0);

    canvas.translate((translate_x + pivot_x, translate_y + pivot_y));
    canvas.rotate(rotation, None);
    canvas.scale((scale_x, scale_y));
    canvas.translate((-pivot_x, -pivot_y));
}

fn best_file(files: &[ResourceFile]) -> Option<&ResourceFile> {
    files.iter().max_by_key(|file| file_rank(&file.path))
}

fn file_rank(path: &str) -> (u8, u32) {
    let lower = path.to_ascii_lowercase();
    let is_xml = lower.ends_with(".xml");
    let is_adaptive_folder = lower.contains("anydpi");
    let density = [
        ("xxxhdpi", 640),
        ("xxhdpi", 480),
        ("xhdpi", 320),
        ("tvdpi", 213),
        ("hdpi", 240),
        ("mdpi", 160),
        ("ldpi", 120),
    ]
    .iter()
    .find(|(name, _)| lower.contains(name))
    .map(|(_, dpi)| *dpi)
    .unwrap_or(160);

    match (is_xml, is_adaptive_folder) {
        (true, true) => (3, density),
        (true, false) => (2, density),
        (false, _) => (1, density),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary_xml::{XmlAttribute, XmlEndElement};

    fn element(name: &str, attributes: Vec<(&str, XmlValue)>) -> XmlEvent {
        XmlEvent::Start(XmlStartElement {
            name: name.to_owned(),
            namespace: None,
            attributes: attributes
                .into_iter()
                .map(|(name, value)| XmlAttribute {
                    name: name.to_owned(),
                    namespace: None,
                    value,
                })
                .collect(),
        })
    }

    fn end(name: &str) -> XmlEvent {
        XmlEvent::End(XmlEndElement {
            name: name.to_owned(),
            namespace: None,
        })
    }

    fn float(value: f32) -> XmlValue {
        XmlValue::Float(value.to_bits())
    }

    fn vector_events(square_color: u32) -> Vec<XmlEvent> {
        vec![
            element(
                "vector",
                vec![
                    ("viewportWidth", float(100.0)),
                    ("viewportHeight", float(100.0)),
                ],
            ),
            element(
                "path",
                vec![
                    ("pathData", XmlValue::String("M0,0H100V100H0Z".to_owned())),
                    ("fillColor", XmlValue::Color(square_color)),
                ],
            ),
            end("path"),
            end("vector"),
        ]
    }

    fn pixel(icon: &LauncherIcon, x: usize, y: usize) -> [u8; 4] {
        let bytes = icon.rgba().unwrap();
        let at = (y * icon.pixels() as usize + x) * 4;
        [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
    }

    fn render_events(events: &[XmlEvent], pixels: u32) -> LauncherIcon {
        let tree = parse_tree(events).unwrap();
        let table = ResourceTable::parse(empty_table()).unwrap();
        let mut archive = empty_archive();
        let mut renderer = IconRenderer::new(&table, &mut archive).unwrap();
        let mut surface = surfaces::raster_n32_premul((pixels as i32, pixels as i32)).unwrap();
        let full = Rect::from_xywh(0.0, 0.0, pixels as f32, pixels as f32);
        renderer
            .draw_xml(&mut surface, &tree, &full, "test", 0)
            .unwrap();

        LauncherIcon {
            image: surface.image_snapshot(),
            pixels,
        }
    }

    fn empty_table() -> Vec<u8> {
        let mut pool = Vec::new();
        pool.extend(0x0001u16.to_le_bytes());
        pool.extend(28u16.to_le_bytes());
        pool.extend(28u32.to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        pool.extend(28u32.to_le_bytes());
        pool.extend(0u32.to_le_bytes());

        let mut table = Vec::new();
        table.extend(0x0002u16.to_le_bytes());
        table.extend(12u16.to_le_bytes());
        table.extend(((12 + pool.len()) as u32).to_le_bytes());
        table.extend(0u32.to_le_bytes());
        table.extend(pool);
        table
    }

    fn empty_archive() -> crate::apk::ApkArchive {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "winedroid-app-icon-test-{}-{}.zip",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let file = std::fs::File::create(&path).unwrap();
        zip::ZipWriter::new(file).finish().unwrap();
        let archive = crate::apk::ApkArchive::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        archive
    }

    #[test]
    fn vector_fill_covers_the_icon() {
        let icon = render_events(&vector_events(0xffff_0000), 32);

        assert_eq!(pixel(&icon, 16, 16), [255, 0, 0, 255]);
        assert_eq!(pixel(&icon, 1, 1), [255, 0, 0, 255]);
    }

    #[test]
    fn vector_fill_alpha_makes_the_fill_translucent() {
        let mut events = vector_events(0xff00_ff00);
        if let XmlEvent::Start(path) = &mut events[1] {
            path.attributes.push(XmlAttribute {
                name: "fillAlpha".to_owned(),
                namespace: None,
                value: float(0.5),
            });
        }
        let icon = render_events(&events, 32);

        let [_, green, _, alpha] = pixel(&icon, 16, 16);
        assert!((120..=135).contains(&alpha), "alpha was {alpha}");
        assert!(green > 0);
    }

    #[test]
    fn group_translation_moves_the_path() {
        let events = vec![
            element(
                "vector",
                vec![
                    ("viewportWidth", float(100.0)),
                    ("viewportHeight", float(100.0)),
                ],
            ),
            element("group", vec![("translateX", float(50.0))]),
            element(
                "path",
                vec![
                    ("pathData", XmlValue::String("M0,0H50V100H0Z".to_owned())),
                    ("fillColor", XmlValue::Color(0xff00_00ff)),
                ],
            ),
            end("path"),
            end("group"),
            end("vector"),
        ];
        let icon = render_events(&events, 32);

        assert_eq!(pixel(&icon, 4, 16)[3], 0);
        assert_eq!(pixel(&icon, 28, 16), [0, 0, 255, 255]);
    }

    #[test]
    fn evenodd_fill_type_leaves_a_hole() {
        let events = vec![
            element(
                "vector",
                vec![
                    ("viewportWidth", float(100.0)),
                    ("viewportHeight", float(100.0)),
                ],
            ),
            element(
                "path",
                vec![
                    (
                        "pathData",
                        XmlValue::String("M0,0H100V100H0ZM25,25H75V75H25Z".to_owned()),
                    ),
                    ("fillColor", XmlValue::Color(0xff00_0000)),
                    ("fillType", XmlValue::Integer(1)),
                ],
            ),
            end("path"),
            end("vector"),
        ];
        let icon = render_events(&events, 40);

        assert_eq!(pixel(&icon, 20, 20)[3], 0);
        assert_eq!(pixel(&icon, 2, 2)[3], 255);
    }

    #[test]
    fn adaptive_icon_is_a_circle_with_foreground_over_background() {
        let events = vec![
            element("adaptive-icon", vec![]),
            element(
                "background",
                vec![("drawable", XmlValue::Color(0xff00_00ff))],
            ),
            end("background"),
            element("foreground", vec![]),
            element(
                "vector",
                vec![
                    ("viewportWidth", float(108.0)),
                    ("viewportHeight", float(108.0)),
                ],
            ),
            element(
                "path",
                vec![
                    ("pathData", XmlValue::String("M44,44H64V64H44Z".to_owned())),
                    ("fillColor", XmlValue::Color(0xffff_0000)),
                ],
            ),
            end("path"),
            end("vector"),
            end("foreground"),
            end("adaptive-icon"),
        ];
        let icon = render_events(&events, 72);

        assert_eq!(pixel(&icon, 36, 36), [255, 0, 0, 255]);
        assert_eq!(pixel(&icon, 36, 8), [0, 0, 255, 255]);
        assert_eq!(pixel(&icon, 1, 1)[3], 0);
    }

    #[test]
    fn unsupported_gradient_path_is_left_out_with_a_note() {
        let events = vec![
            element(
                "vector",
                vec![
                    ("viewportWidth", float(10.0)),
                    ("viewportHeight", float(10.0)),
                ],
            ),
            element(
                "path",
                vec![("pathData", XmlValue::String("M0,0H10V10H0Z".to_owned()))],
            ),
            element("attr", vec![]),
            end("attr"),
            end("path"),
            end("vector"),
        ];
        let icon = render_events(&events, 16);

        assert_eq!(pixel(&icon, 8, 8)[3], 0);
    }

    #[test]
    fn density_and_format_ranking_prefers_adaptive_xml_then_the_sharpest_raster() {
        let files = |paths: &[&str]| -> Vec<ResourceFile> {
            paths
                .iter()
                .map(|path| ResourceFile {
                    resource_id: 1,
                    type_name: "mipmap".to_owned(),
                    key_name: "ic_launcher".to_owned(),
                    path: (*path).to_owned(),
                })
                .collect()
        };

        let both = files(&[
            "res/mipmap-hdpi-v4/ic_launcher.png",
            "res/mipmap-anydpi-v26/ic_launcher.xml",
            "res/mipmap-xxxhdpi-v4/ic_launcher.png",
        ]);
        assert_eq!(
            best_file(&both).unwrap().path,
            "res/mipmap-anydpi-v26/ic_launcher.xml"
        );

        let rasters = files(&[
            "res/mipmap-mdpi-v4/ic_launcher.png",
            "res/mipmap-xxhdpi-v4/ic_launcher.png",
            "res/mipmap-xhdpi-v4/ic_launcher.png",
        ]);
        assert_eq!(
            best_file(&rasters).unwrap().path,
            "res/mipmap-xxhdpi-v4/ic_launcher.png"
        );
    }

    #[test]
    fn icon_size_limits_are_enforced() {
        let missing = Path::new("does-not-exist.apk");

        assert!(render_launcher_icon(missing, 8).is_err());
        assert!(render_launcher_icon(missing, 4096).is_err());
    }
}
