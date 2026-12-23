use std::collections::BTreeSet;

use crate::android_framework;
use crate::binary_xml::{XmlEvent, XmlStartElement, XmlValue};
use crate::error::{FenestraError, Result};
use crate::resource_table::{self, ResourcePrimitive, ResourceTable};
use crate::theme::LayoutTheme;
use crate::ui::{
    ActivityImageContent, ResolvedShapeDrawable, ResolvedShapeKind, ResolvedVectorDrawable,
    ResolvedVectorGroup, ResolvedVectorPath,
};

struct DrawableResolutionContext<'a> {
    apk: Option<&'a crate::apk::CachedApk>,
    resources: &'a [u8],
    table: Option<&'a std::sync::Arc<ResourceTable>>,
    theme: &'a LayoutTheme,
}

pub(crate) fn resolve_xml_drawable(
    apk: Option<&crate::apk::CachedApk>,
    source: &str,
    events: &[XmlEvent],
    resources: &[u8],
    table: Option<&std::sync::Arc<ResourceTable>>,
    theme: &LayoutTheme,
) -> Result<ActivityImageContent> {
    let context = DrawableResolutionContext {
        apk,
        resources,
        table,
        theme,
    };
    let root = android_xml_drawable_root(events)?;

    match root {
        "vector" => parse_android_vector_drawable(&context, events)
            .map(ActivityImageContent::Vector)
            .map_err(|error| {
                FenestraError::with_source(
                    format!("failed to decode Android vector drawable `{source}`"),
                    error,
                )
            }),
        "shape" => parse_android_shape_drawable(&context, events)
            .map(ActivityImageContent::Shape)
            .map_err(|error| {
                FenestraError::with_source(
                    format!("failed to decode Android shape drawable `{source}`"),
                    error,
                )
            }),
        other => Err(FenestraError::new(format!(
            "unsupported Android XML drawable root `{other}` in `{source}`"
        ))),
    }
}

fn android_xml_drawable_root(events: &[XmlEvent]) -> Result<&str> {
    events
        .iter()
        .find_map(|event| match event {
            XmlEvent::Start(element) => Some(element.name.as_str()),
            _ => None,
        })
        .ok_or_else(|| FenestraError::new("Android XML drawable has no root element"))
}

// cite: frameworks-base VectorDrawable.java#updateStateFromTypedArray, inflateChildElements
fn parse_android_vector_drawable(
    context: &DrawableResolutionContext<'_>,
    events: &[XmlEvent],
) -> Result<ResolvedVectorDrawable> {
    let mut viewport_width = None;
    let mut viewport_height = None;
    let mut intrinsic_width = None;
    let mut intrinsic_height = None;
    let mut tint_color = None;
    let mut groups = Vec::new();
    let mut paths = Vec::new();
    let mut root_seen = false;

    for event in events {
        match event {
            XmlEvent::Start(element) if element.name == "vector" => {
                root_seen = true;
                viewport_width = Some(required_vector_float(element, "viewportWidth", context)?);
                viewport_height = Some(required_vector_float(element, "viewportHeight", context)?);
                intrinsic_width = optional_vector_dimension_px(element, "width", context);
                intrinsic_height = optional_vector_dimension_px(element, "height", context);
                tint_color = optional_vector_color(element, "tint", context)?;
            }
            XmlEvent::Start(element) if element.name == "group" => {
                groups.push(parse_android_vector_group(element, context)?);
            }
            XmlEvent::End(element) if element.name == "group" => {
                groups.pop().ok_or_else(|| {
                    FenestraError::new("Android vector drawable closed an unopened group")
                })?;
            }
            XmlEvent::Start(element) if element.name == "path" => {
                paths.push(parse_android_vector_path(element, &groups, context)?);
            }
            _ => {}
        }
    }

    if !root_seen {
        return Err(FenestraError::new(
            "Android XML drawable root is not a vector element",
        ));
    }

    let viewport_width = viewport_width.unwrap_or(0.0);
    let viewport_height = viewport_height.unwrap_or(0.0);
    if viewport_width <= 0.0 || viewport_height <= 0.0 {
        return Err(FenestraError::new(format!(
            "Android vector drawable has invalid viewport {viewport_width}x{viewport_height}"
        )));
    }

    Ok(ResolvedVectorDrawable {
        viewport_width,
        viewport_height,
        intrinsic_width,
        intrinsic_height,
        tint_color,
        paths,
    })
}

fn optional_vector_dimension_px(
    element: &XmlStartElement,
    name: &str,
    context: &DrawableResolutionContext<'_>,
) -> Option<f32> {
    let attr = element.attribute(name)?;
    match attr.value {
        XmlValue::Dimension(raw) => {
            let px = crate::layout_render::complex_dimension_to_px(raw);
            (px > 0).then_some(px as f32)
        }
        XmlValue::Integer(px) if px > 0 => Some(px as f32),
        XmlValue::Reference(id) if id != 0 => {
            let resource = if let Some(table) = context.table {
                table
                    .resolve_value_references_for_config(id, context.theme.config)
                    .ok()
                    .flatten()
            } else {
                resource_table::resolve_resource_value_references_for_config(
                    context.resources,
                    id,
                    context.theme.config,
                )
                .ok()
                .flatten()
            }?;
            match resource.value {
                ResourcePrimitive::Dimension(raw) => {
                    let px = crate::layout_render::complex_dimension_to_px(raw);
                    (px > 0).then_some(px as f32)
                }
                ResourcePrimitive::Integer(px) if px > 0 => Some(px as f32),
                _ => None,
            }
        }
        _ => None,
    }
}

// cite: frameworks-base GradientDrawable.java#updateStateFromTypedArray, updateGradientDrawableSolid, updateDrawableCorners, updateGradientDrawableStroke, updateGradientDrawableSize
fn parse_android_shape_drawable(
    context: &DrawableResolutionContext<'_>,
    events: &[XmlEvent],
) -> Result<ResolvedShapeDrawable> {
    let mut root_seen = false;
    let mut solid_color = None;
    let mut shape_type = 0i32;
    let mut inner_radius_ratio = 3.0f32;
    let mut thickness_ratio = 9.0f32;
    let mut corner_radii = [0.0f32; 4];
    let mut stroke_color = None;
    let mut stroke_width = 0.0f32;
    let mut intrinsic_width = None;
    let mut intrinsic_height = None;

    for event in events {
        match event {
            XmlEvent::Start(element) if element.name == "shape" => {
                root_seen = true;
                if let Some(attr) = element.attribute("shape") {
                    shape_type = match &attr.value {
                        XmlValue::Integer(v) => *v,
                        XmlValue::String(name) => match name.as_str() {
                            "oval" => 1,
                            "line" => 2,
                            "ring" => 3,
                            _ => 0,
                        },
                        _ => 0,
                    };
                }
                if let Ok(Some(r)) = optional_vector_float(element, "innerRadiusRatio", context) {
                    if r > 0.0 {
                        inner_radius_ratio = r;
                    }
                }
                if let Ok(Some(t)) = optional_vector_float(element, "thicknessRatio", context) {
                    if t > 0.0 {
                        thickness_ratio = t;
                    }
                }
            }
            XmlEvent::Start(element) if element.name == "solid" => {
                solid_color = optional_vector_color(element, "color", context)?;
            }
            XmlEvent::Start(element) if element.name == "corners" => {
                let base = optional_vector_dimension_px(element, "radius", context).unwrap_or(0.0);
                let tl =
                    optional_vector_dimension_px(element, "topLeftRadius", context).unwrap_or(base);
                let tr = optional_vector_dimension_px(element, "topRightRadius", context)
                    .unwrap_or(base);
                let br = optional_vector_dimension_px(element, "bottomRightRadius", context)
                    .unwrap_or(base);
                let bl = optional_vector_dimension_px(element, "bottomLeftRadius", context)
                    .unwrap_or(base);
                corner_radii = [tl, tr, br, bl];
            }
            XmlEvent::Start(element) if element.name == "stroke" => {
                stroke_color = optional_vector_color(element, "color", context)?;
                if let Some(width) = optional_vector_dimension_px(element, "width", context) {
                    stroke_width = width;
                }
            }
            XmlEvent::Start(element) if element.name == "size" => {
                intrinsic_width = optional_vector_dimension_px(element, "width", context);
                intrinsic_height = optional_vector_dimension_px(element, "height", context);
            }
            _ => {}
        }
    }

    if !root_seen {
        return Err(FenestraError::new(
            "Android XML drawable root is not a shape element",
        ));
    }

    if solid_color.is_none() && stroke_color.is_none() {
        return Err(FenestraError::new(
            "Android shape drawable without solid color is not implemented",
        ));
    }

    let shape = match shape_type {
        1 => ResolvedShapeKind::Oval,
        2 => ResolvedShapeKind::Line,
        3 => ResolvedShapeKind::Ring {
            inner_radius_ratio,
            thickness_ratio,
        },
        _ => ResolvedShapeKind::Rectangle { corner_radii },
    };

    Ok(ResolvedShapeDrawable {
        solid_color: solid_color.unwrap_or(0x0000_0000),
        shape,
        stroke_color,
        stroke_width,
        intrinsic_width,
        intrinsic_height,
    })
}

fn parse_android_vector_group(
    element: &XmlStartElement,
    context: &DrawableResolutionContext<'_>,
) -> Result<ResolvedVectorGroup> {
    Ok(ResolvedVectorGroup {
        scale_x: optional_vector_float(element, "scaleX", context)?.unwrap_or(1.0),
        scale_y: optional_vector_float(element, "scaleY", context)?.unwrap_or(1.0),
        translate_x: optional_vector_float(element, "translateX", context)?.unwrap_or(0.0),
        translate_y: optional_vector_float(element, "translateY", context)?.unwrap_or(0.0),
    })
}

fn parse_android_vector_path(
    element: &XmlStartElement,
    groups: &[ResolvedVectorGroup],
    context: &DrawableResolutionContext<'_>,
) -> Result<ResolvedVectorPath> {
    let data = required_vector_string(element, "pathData")?;
    let fill_color = optional_vector_color(element, "fillColor", context)?.unwrap_or(0xff00_0000);
    let fill_alpha = optional_vector_float(element, "fillAlpha", context)?.unwrap_or(1.0);

    Ok(ResolvedVectorPath {
        data,
        fill_color,
        fill_alpha,
        groups: groups.to_vec(),
    })
}

fn required_vector_float(
    element: &XmlStartElement,
    name: &str,
    context: &DrawableResolutionContext<'_>,
) -> Result<f32> {
    optional_vector_float(element, name, context)?.ok_or_else(|| {
        FenestraError::new(format!(
            "Android vector `{}` element is missing required `{name}` attribute",
            element.name
        ))
    })
}

fn optional_vector_float(
    element: &XmlStartElement,
    name: &str,
    context: &DrawableResolutionContext<'_>,
) -> Result<Option<f32>> {
    let Some(attribute) = element.attribute(name) else {
        return Ok(None);
    };

    match &attribute.value {
        XmlValue::Float(value) => Ok(Some(f32::from_bits(*value))),
        XmlValue::Integer(value) => Ok(Some(*value as f32)),
        XmlValue::Hex(value) => Ok(Some(*value as f32)),
        XmlValue::Dimension(value) | XmlValue::Fraction(value) => {
            Ok(Some(resource_table::complex_to_float(*value)))
        }
        XmlValue::Reference(resource_id) => {
            resolve_vector_float_reference(context, *resource_id).map(Some)
        }
        XmlValue::String(value) => value.parse::<f32>().map(Some).map_err(|error| {
            FenestraError::with_source(
                format!("Android vector attribute `{name}` is not a float"),
                error,
            )
        }),
        value => Err(FenestraError::new(format!(
            "Android vector attribute `{name}` has unsupported float value `{value}`"
        ))),
    }
}

fn required_vector_string(element: &XmlStartElement, name: &str) -> Result<String> {
    let Some(attribute) = element.attribute(name) else {
        return Err(FenestraError::new(format!(
            "Android vector `{}` element is missing required `{name}` attribute",
            element.name
        )));
    };

    match &attribute.value {
        XmlValue::String(value) => Ok(value.clone()),
        value => Err(FenestraError::new(format!(
            "Android vector attribute `{name}` has unsupported string value `{value}`"
        ))),
    }
}

fn optional_vector_color(
    element: &XmlStartElement,
    name: &str,
    context: &DrawableResolutionContext<'_>,
) -> Result<Option<u32>> {
    let Some(attribute) = element.attribute(name) else {
        return Ok(None);
    };

    match &attribute.value {
        XmlValue::Color(value) | XmlValue::Hex(value) => Ok(Some(*value)),
        XmlValue::Integer(value) => Ok(Some(*value as u32)),
        XmlValue::Reference(resource_id) => {
            resolve_vector_color_reference(context, *resource_id).map(Some)
        }
        XmlValue::AttributeReference(attribute_id) => {
            resolve_vector_theme_color_attribute(context, *attribute_id).map(Some)
        }
        XmlValue::String(value) => parse_vector_color_string(value).map(Some),
        value => Err(FenestraError::new(format!(
            "Android vector attribute `{name}` has unsupported color value `{value}`"
        ))),
    }
}

fn resolve_vector_float_reference(
    context: &DrawableResolutionContext<'_>,
    resource_id: u32,
) -> Result<f32> {
    let value = resolve_vector_resource_reference(context, resource_id, "float")?;

    match value {
        ResourcePrimitive::Float(value) => Ok(f32::from_bits(value)),
        ResourcePrimitive::Dimension(value) | ResourcePrimitive::Fraction(value) => {
            Ok(resource_table::complex_to_float(value))
        }
        ResourcePrimitive::Integer(value) => Ok(value as f32),
        ResourcePrimitive::Hex(value) => Ok(value as f32),
        ResourcePrimitive::String(value) => value.parse::<f32>().map_err(|error| {
            FenestraError::with_source(
                format!("Android vector float resource 0x{resource_id:08x} is not a float"),
                error,
            )
        }),
        value => Err(FenestraError::new(format!(
            "Android vector float resource 0x{resource_id:08x} has unsupported value {value:?}"
        ))),
    }
}

fn resolve_vector_color_reference(
    context: &DrawableResolutionContext<'_>,
    resource_id: u32,
) -> Result<u32> {
    let value = resolve_vector_resource_reference(context, resource_id, "color")?;

    match value {
        ResourcePrimitive::Color(value) | ResourcePrimitive::Hex(value) => Ok(value),
        ResourcePrimitive::Integer(value) => Ok(value as u32),
        // cite: frameworks-base VectorDrawable.java#updateTintFilter
        // cite: frameworks-base ColorStateList.java#createFromXml
        ResourcePrimitive::String(path) if path.ends_with(".xml") => {
            if let Some(color) = resolve_vector_color_state_list_xml(context, &path)? {
                return Ok(color);
            }
            Err(FenestraError::new(format!(
                "Android vector color resource 0x{resource_id:08x} has unsupported value String({path:?})"
            )))
        }
        ResourcePrimitive::String(value) => parse_vector_color_string(&value),
        value => Err(FenestraError::new(format!(
            "Android vector color resource 0x{resource_id:08x} has unsupported value {value:?}"
        ))),
    }
}

fn resolve_vector_color_state_list_xml(
    context: &DrawableResolutionContext<'_>,
    path: &str,
) -> Result<Option<u32>> {
    let Some(apk) = context.apk else {
        return Ok(None);
    };
    let mut cache = match context.table {
        Some(table) => {
            super::resource::LayoutResolutionCache::with_table(std::sync::Arc::clone(table))
        }
        None => super::resource::LayoutResolutionCache::default(),
    };
    super::resource::color_state_list_default_color(
        apk,
        context.resources,
        context.theme,
        &mut cache,
        path,
    )
}

fn resolve_vector_resource_reference(
    context: &DrawableResolutionContext<'_>,
    resource_id: u32,
    value_kind: &str,
) -> Result<ResourcePrimitive> {
    const MAX_REFERENCE_COUNT: usize = 20;
    let mut current_id = resource_id;
    let mut reference_count = 0;
    let mut visited = BTreeSet::new();

    loop {
        if !visited.insert(current_id) {
            return Err(FenestraError::new(format!(
                "Android vector {value_kind} resource reference cycle reached 0x{current_id:08x}"
            )));
        }

        if let Some(color) = android_framework::color_resource(current_id) {
            return Ok(ResourcePrimitive::Color(color));
        }

        // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource, ResTable::resolveReference
        let resource = match context.table {
            Some(table) => table.resolve_value_for_config(current_id, context.theme.config)?,
            None => resource_table::resolve_resource_value_for_config(
                context.resources,
                current_id,
                context.theme.config,
            )?,
        };
        let Some(resource) = resource else {
            return Err(FenestraError::new(format!(
                "Android vector {value_kind} resource 0x{current_id:08x} was not found"
            )));
        };

        let next_id = match &resource.value {
            ResourcePrimitive::Reference(next_id) => *next_id,
            _ => return Ok(resource.value),
        };
        if next_id == 0 {
            return Ok(resource.value);
        }
        if reference_count == MAX_REFERENCE_COUNT {
            return Err(FenestraError::new(format!(
                "Android vector {value_kind} resource 0x{resource_id:08x} exceeded {MAX_REFERENCE_COUNT} references"
            )));
        }

        reference_count += 1;
        current_id = next_id;
    }
}

fn resolve_vector_theme_color_attribute(
    context: &DrawableResolutionContext<'_>,
    attribute_id: u32,
) -> Result<u32> {
    // cite: frameworks-base Resources.java#resolveAttribute
    // cite: frameworks-base VectorDrawable.java#applyTheme, canApplyTheme
    let result = match context.table {
        Some(table) => crate::theme::resolve_layout_theme_color_attribute_from_table(
            table,
            Some(context.theme),
            attribute_id,
        ),
        None => crate::theme::resolve_layout_theme_color_attribute(
            context.resources,
            Some(context.theme),
            attribute_id,
        ),
    };
    if let Ok(color) = result {
        return Ok(color);
    }
    if context.apk.is_some() {
        let mut theme_cache = match context.table {
            Some(table) => {
                crate::theme::ThemeResolutionCache::with_table(std::sync::Arc::clone(table))
            }
            None => crate::theme::ThemeResolutionCache::default(),
        };
        let mut current = Some(ResourcePrimitive::Attribute(attribute_id));
        for _ in 0..20 {
            match current.take() {
                Some(ResourcePrimitive::Attribute(attr_id)) => {
                    current = crate::theme::resolve_layout_theme_attribute_cached(
                        context.resources,
                        context.theme,
                        &mut theme_cache,
                        attr_id,
                    );
                }
                Some(ResourcePrimitive::Reference(res_id)) if res_id != 0 => {
                    current = resolve_vector_resource_reference(context, res_id, "color").ok();
                }
                Some(ResourcePrimitive::String(path)) if path.ends_with(".xml") => {
                    if let Some(color) = resolve_vector_color_state_list_xml(context, &path)? {
                        return Ok(color);
                    }
                    break;
                }
                _ => break,
            }
        }
    }
    result.map_err(|error| {
        FenestraError::with_source(
            format!("failed to resolve Android vector theme color attribute 0x{attribute_id:08x}"),
            error,
        )
    })
}

fn parse_vector_color_string(value: &str) -> Result<u32> {
    let Some(hex) = value.strip_prefix('#') else {
        return Err(FenestraError::new(format!(
            "Android vector color `{value}` is not a hex color"
        )));
    };
    let parsed = u32::from_str_radix(hex, 16).map_err(|error| {
        FenestraError::with_source(format!("Android vector color `{value}` is invalid"), error)
    })?;

    match hex.len() {
        6 => Ok(0xff00_0000 | parsed),
        8 => Ok(parsed),
        _ => Err(FenestraError::new(format!(
            "Android vector color `{value}` must be #RRGGBB or #AARRGGBB"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary_xml::XmlAttribute;

    fn configured_value_resource_table(
        type_name: &str,
        key_name: &str,
        global_values: &[&str],
        default_value_type: u8,
        default_value: u32,
        configured_value_type: u8,
        configured_value: u32,
    ) -> Vec<u8> {
        configured_entries_resource_table(
            type_name,
            &[key_name],
            global_values,
            &[(default_value_type, default_value)],
            &[(configured_value_type, configured_value)],
        )
    }

    fn configured_entries_resource_table(
        type_name: &str,
        key_names: &[&str],
        global_values: &[&str],
        default_entries: &[(u8, u32)],
        configured_entries: &[(u8, u32)],
    ) -> Vec<u8> {
        assert_eq!(key_names.len(), default_entries.len());
        assert_eq!(key_names.len(), configured_entries.len());
        let global_strings = resource_string_pool(global_values);
        let type_strings = resource_string_pool(&[type_name]);
        let key_strings = resource_string_pool(key_names);
        let type_chunks = [
            resource_type_chunk(default_entries, Vec::new()),
            resource_type_chunk(configured_entries, landscape_resource_config()),
        ];
        let type_strings_offset = 288u32;
        let key_strings_offset = type_strings_offset + type_strings.len() as u32;
        let type_chunks_size = type_chunks.iter().map(Vec::len).sum::<usize>();
        let package_size = 288 + type_strings.len() + key_strings.len() + type_chunks_size;
        let mut package = Vec::new();

        push_resource_u16(&mut package, 0x0200);
        push_resource_u16(&mut package, 288);
        push_resource_u32(&mut package, package_size as u32);
        push_resource_u32(&mut package, 0x7f);
        package.extend(vec![0; 256]);
        push_resource_u32(&mut package, type_strings_offset);
        push_resource_u32(&mut package, 0);
        push_resource_u32(&mut package, key_strings_offset);
        push_resource_u32(&mut package, 0);
        push_resource_u32(&mut package, 0);
        package.extend(type_strings);
        package.extend(key_strings);
        for type_chunk in type_chunks {
            package.extend(type_chunk);
        }

        let table_size = 12 + global_strings.len() + package.len();
        let mut table = Vec::new();
        push_resource_u16(&mut table, 0x0002);
        push_resource_u16(&mut table, 12);
        push_resource_u32(&mut table, table_size as u32);
        push_resource_u32(&mut table, 1);
        table.extend(global_strings);
        table.extend(package);
        table
    }

    fn resource_type_chunk(entries: &[(u8, u32)], config: Vec<u8>) -> Vec<u8> {
        let header_size = 20 + config.len();
        let entries_start = header_size + entries.len() * 4;
        let chunk_size = entries_start + entries.len() * 16;
        let mut chunk = Vec::new();
        push_resource_u16(&mut chunk, 0x0201);
        push_resource_u16(&mut chunk, header_size as u16);
        push_resource_u32(&mut chunk, chunk_size as u32);
        chunk.push(0x01);
        chunk.push(0);
        push_resource_u16(&mut chunk, 0);
        push_resource_u32(&mut chunk, entries.len() as u32);
        push_resource_u32(&mut chunk, entries_start as u32);
        chunk.extend(config);
        for index in 0..entries.len() {
            push_resource_u32(&mut chunk, (index * 16) as u32);
        }
        for (key_index, (value_type, value)) in entries.iter().enumerate() {
            push_resource_u16(&mut chunk, 8);
            push_resource_u16(&mut chunk, 0);
            push_resource_u32(&mut chunk, key_index as u32);
            push_resource_u16(&mut chunk, 8);
            chunk.push(0);
            chunk.push(*value_type);
            push_resource_u32(&mut chunk, *value);
        }
        chunk
    }

    fn landscape_resource_config() -> Vec<u8> {
        let mut config = vec![0; 36];
        write_resource_u32(&mut config, 0, 36);
        config[12] = 2;
        write_resource_u16(&mut config, 32, 1000);
        write_resource_u16(&mut config, 34, 600);
        config
    }

    fn resource_string_pool(values: &[&str]) -> Vec<u8> {
        let mut string_data = Vec::new();
        let mut offsets = Vec::new();
        for value in values {
            offsets.push(string_data.len() as u32);
            string_data.push(value.len() as u8);
            string_data.push(value.len() as u8);
            string_data.extend(value.as_bytes());
            string_data.push(0);
        }

        let header_size = 28usize;
        let strings_start = header_size + values.len() * 4;
        let chunk_size = strings_start + string_data.len();
        let mut pool = Vec::new();
        push_resource_u16(&mut pool, 0x0001);
        push_resource_u16(&mut pool, header_size as u16);
        push_resource_u32(&mut pool, chunk_size as u32);
        push_resource_u32(&mut pool, values.len() as u32);
        push_resource_u32(&mut pool, 0);
        push_resource_u32(&mut pool, 0x0000_0100);
        push_resource_u32(&mut pool, strings_start as u32);
        push_resource_u32(&mut pool, 0);
        for offset in offsets {
            push_resource_u32(&mut pool, offset);
        }
        pool.extend(string_data);
        pool
    }

    fn push_resource_u16(data: &mut Vec<u8>, value: u16) {
        data.extend(value.to_le_bytes());
    }

    fn push_resource_u32(data: &mut Vec<u8>, value: u32) {
        data.extend(value.to_le_bytes());
    }

    fn write_resource_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_resource_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn default_theme() -> LayoutTheme {
        LayoutTheme {
            styles: Vec::new(),
            config: resource_table::ResourceResolutionConfig::default(),
        }
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
    #[test]
    fn drawable_file_alias_cycle_and_excessive_depth_fail_explicitly() {
        let config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let cycle_entries = [(0x01, 0x7f01_0001), (0x01, 0x7f01_0000)];
        let cycle_resources = configured_entries_resource_table(
            "drawable",
            &["cycle_a", "cycle_b"],
            &[],
            &cycle_entries,
            &cycle_entries,
        );
        let cycle_error =
            resource_table::resolve_resource_file_for_config(&cycle_resources, 0x7f01_0000, config)
                .expect_err("drawable alias cycle should fail");

        let key_names = [
            "reference_00",
            "reference_01",
            "reference_02",
            "reference_03",
            "reference_04",
            "reference_05",
            "reference_06",
            "reference_07",
            "reference_08",
            "reference_09",
            "reference_10",
            "reference_11",
            "reference_12",
            "reference_13",
            "reference_14",
            "reference_15",
            "reference_16",
            "reference_17",
            "reference_18",
            "reference_19",
            "reference_20",
            "terminal",
        ];
        let mut depth_entries = Vec::new();
        for index in 0..21 {
            depth_entries.push((0x01, 0x7f01_0000 + index + 1));
        }
        depth_entries.push((0x03, 0));
        let depth_resources = configured_entries_resource_table(
            "drawable",
            &key_names,
            &["res/drawable/icon.xml"],
            &depth_entries,
            &depth_entries,
        );
        let boundary =
            resource_table::resolve_resource_file_for_config(&depth_resources, 0x7f01_0001, config)
                .expect("twenty drawable aliases should resolve")
                .expect("terminal drawable should exist");
        let depth_error =
            resource_table::resolve_resource_file_for_config(&depth_resources, 0x7f01_0000, config)
                .expect_err("drawable alias depth should be bounded");

        assert!(cycle_error.to_string().contains("reference cycle"));
        assert_eq!(boundary.path, "res/drawable/icon.xml");
        assert!(depth_error.to_string().contains("exceeded 20 references"));
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource, ResTable::resolveReference
    // cite: frameworks-base VectorDrawable.java#updateStateFromTypedArray
    // cite: frameworks-base GradientDrawable.java#updateGradientDrawableSolid
    #[test]
    fn resource_references_inside_vector_and_shape_use_drawable_display_config() {
        let resources = configured_value_resource_table(
            "color",
            "icon_color",
            &[],
            0x1c,
            0xffff_0000,
            0x1c,
            0xff00_ff00,
        );
        let mut theme = default_theme();
        theme.config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let context = DrawableResolutionContext {
            resources: &resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let path = XmlStartElement {
            name: "path".to_owned(),
            namespace: None,
            attributes: vec![
                XmlAttribute {
                    name: "pathData".to_owned(),
                    namespace: None,
                    value: XmlValue::String("M0,0 L1,1".to_owned()),
                },
                XmlAttribute {
                    name: "fillColor".to_owned(),
                    namespace: None,
                    value: XmlValue::Reference(0x7f01_0000),
                },
            ],
        };
        let vector_path = parse_android_vector_path(&path, &[], &context)
            .expect("vector resource color should resolve");
        let shape_events = vec![
            XmlEvent::Start(XmlStartElement {
                name: "shape".to_owned(),
                namespace: None,
                attributes: Vec::new(),
            }),
            XmlEvent::Start(XmlStartElement {
                name: "solid".to_owned(),
                namespace: None,
                attributes: vec![XmlAttribute {
                    name: "color".to_owned(),
                    namespace: None,
                    value: XmlValue::Reference(0x7f01_0000),
                }],
            }),
        ];
        let shape = parse_android_shape_drawable(&context, &shape_events)
            .expect("shape resource color should resolve");

        let dimension_resources = configured_value_resource_table(
            "dimen",
            "icon_viewport",
            &[],
            0x05,
            0x0000_0800,
            0x05,
            0x0000_1800,
        );
        let dimension_context = DrawableResolutionContext {
            resources: &dimension_resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let vector = XmlStartElement {
            name: "vector".to_owned(),
            namespace: None,
            attributes: vec![XmlAttribute {
                name: "viewportWidth".to_owned(),
                namespace: None,
                value: XmlValue::Reference(0x7f01_0000),
            }],
        };
        let viewport_width = required_vector_float(&vector, "viewportWidth", &dimension_context)
            .expect("vector dimension resource should resolve");

        assert_eq!(vector_path.fill_color, 0xff00_ff00);
        assert_eq!(shape.solid_color, 0xff00_ff00);
        assert_eq!(viewport_width, 24.0);
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
    #[test]
    fn resource_aliases_inside_vector_color_and_dimension_follow_configured_chain() {
        let config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let mut theme = default_theme();
        theme.config = config;
        let color_resources = configured_entries_resource_table(
            "color",
            &["icon_color_alias", "icon_color"],
            &[],
            &[(0x01, 0x7f01_0001), (0x1c, 0xffff_0000)],
            &[(0x01, 0x7f01_0001), (0x1c, 0xff00_ff00)],
        );
        let color_context = DrawableResolutionContext {
            resources: &color_resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let color = resolve_vector_color_reference(&color_context, 0x7f01_0000)
            .expect("configured color alias should resolve");

        let dimension_resources = configured_entries_resource_table(
            "dimen",
            &["icon_viewport_alias", "icon_viewport"],
            &[],
            &[(0x01, 0x7f01_0001), (0x05, 0x0000_0800)],
            &[(0x01, 0x7f01_0001), (0x05, 0x0000_1800)],
        );
        let dimension_context = DrawableResolutionContext {
            resources: &dimension_resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let dimension = resolve_vector_float_reference(&dimension_context, 0x7f01_0000)
            .expect("configured dimension alias should resolve");

        assert_eq!(color, 0xff00_ff00);
        assert_eq!(dimension, 24.0);
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
    #[test]
    fn vector_resource_reference_resolution_treats_zero_as_terminal_null() {
        let resources = configured_entries_resource_table(
            "color",
            &["optional_icon_color"],
            &[],
            &[(0x01, 0)],
            &[(0x01, 0)],
        );
        let theme = default_theme();
        let context = DrawableResolutionContext {
            resources: &resources,
            table: None,
            theme: &theme,
            apk: None,
        };

        assert_eq!(
            resolve_vector_resource_reference(&context, 0x7f01_0000, "color")
                .expect("null vector resource reference should remain a typed value"),
            ResourcePrimitive::Reference(0),
        );
    }

    // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
    #[test]
    fn resource_alias_cycles_and_excessive_depth_fail_explicitly() {
        let config =
            resource_table::ResourceResolutionConfig::android_with_display(35, 0, 1000, 600);
        let mut theme = default_theme();
        theme.config = config;
        let cycle_entries = [(0x01, 0x7f01_0001), (0x01, 0x7f01_0000)];
        let cycle_resources = configured_entries_resource_table(
            "color",
            &["cycle_a", "cycle_b"],
            &[],
            &cycle_entries,
            &cycle_entries,
        );
        let cycle_context = DrawableResolutionContext {
            resources: &cycle_resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let cycle_error = resolve_vector_color_reference(&cycle_context, 0x7f01_0000)
            .expect_err("resource alias cycle should fail");

        let key_names = [
            "reference_00",
            "reference_01",
            "reference_02",
            "reference_03",
            "reference_04",
            "reference_05",
            "reference_06",
            "reference_07",
            "reference_08",
            "reference_09",
            "reference_10",
            "reference_11",
            "reference_12",
            "reference_13",
            "reference_14",
            "reference_15",
            "reference_16",
            "reference_17",
            "reference_18",
            "reference_19",
            "reference_20",
            "terminal",
        ];
        let mut depth_entries = Vec::new();
        for index in 0..21 {
            depth_entries.push((0x01, 0x7f01_0000 + index + 1));
        }
        depth_entries.push((0x1c, 0xff00_ff00));
        let depth_resources = configured_entries_resource_table(
            "color",
            &key_names,
            &[],
            &depth_entries,
            &depth_entries,
        );
        let depth_context = DrawableResolutionContext {
            resources: &depth_resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let depth_error = resolve_vector_color_reference(&depth_context, 0x7f01_0000)
            .expect_err("resource alias depth should be bounded");

        assert!(cycle_error.to_string().contains("reference cycle"));
        assert!(depth_error.to_string().contains("exceeded 20 references"));
    }

    // cite: frameworks-base Resources.java#resolveAttribute
    // cite: frameworks-base VectorDrawable.java#applyTheme, canApplyTheme
    // cite: frameworks-base GradientDrawable.java#applyTheme, canApplyTheme
    #[test]
    fn vector_and_shape_theme_color_attributes_use_activity_image_theme() {
        let attribute_id = 0x7f04_0000;
        let resources = crate::theme::test_theme_color_resource_table(attribute_id, 0xff12_3456);
        let mut theme = default_theme();
        theme.styles = vec![crate::theme::LayoutThemeStyle {
            resource_id: 0x7f01_0000,
            force: true,
        }];
        let context = DrawableResolutionContext {
            resources: &resources,
            table: None,
            theme: &theme,
            apk: None,
        };
        let path = XmlStartElement {
            name: "path".to_owned(),
            namespace: None,
            attributes: vec![
                XmlAttribute {
                    name: "pathData".to_owned(),
                    namespace: None,
                    value: XmlValue::String("M0,0 L1,1".to_owned()),
                },
                XmlAttribute {
                    name: "fillColor".to_owned(),
                    namespace: None,
                    value: XmlValue::AttributeReference(attribute_id),
                },
            ],
        };
        let vector_path = parse_android_vector_path(&path, &[], &context)
            .expect("vector theme color should resolve");
        let shape = parse_android_shape_drawable(
            &context,
            &[
                XmlEvent::Start(XmlStartElement {
                    name: "shape".to_owned(),
                    namespace: None,
                    attributes: Vec::new(),
                }),
                XmlEvent::Start(XmlStartElement {
                    name: "solid".to_owned(),
                    namespace: None,
                    attributes: vec![XmlAttribute {
                        name: "color".to_owned(),
                        namespace: None,
                        value: XmlValue::AttributeReference(attribute_id),
                    }],
                }),
            ],
        )
        .expect("shape theme color should resolve");

        assert_eq!(vector_path.fill_color, 0xff12_3456);
        assert_eq!(shape.solid_color, 0xff12_3456);
    }

    // cite: frameworks-base Resources.java#resolveAttribute
    // cite: frameworks-base VectorDrawable.java#applyTheme, canApplyTheme
    #[test]
    fn vector_theme_color_attribute_missing_from_activity_theme_errors() {
        let theme = default_theme();
        let context = DrawableResolutionContext {
            resources: &[],
            table: None,
            theme: &theme,
            apk: None,
        };

        let error = resolve_vector_theme_color_attribute(&context, 0x7f04_0000)
            .expect_err("missing vector theme attribute should fail");

        assert!(error.to_string().contains("was not found in active theme"));
    }

    #[test]
    fn parses_shape_drawable_solid_color() {
        let events = vec![
            XmlEvent::Start(XmlStartElement {
                name: "shape".to_owned(),
                namespace: None,
                attributes: Vec::new(),
            }),
            XmlEvent::Start(XmlStartElement {
                name: "solid".to_owned(),
                namespace: None,
                attributes: vec![XmlAttribute {
                    name: "color".to_owned(),
                    namespace: None,
                    value: XmlValue::Color(0x1f00_0000),
                }],
            }),
        ];

        let theme = default_theme();
        let context = DrawableResolutionContext {
            resources: &[],
            table: None,
            theme: &theme,
            apk: None,
        };
        let shape = parse_android_shape_drawable(&context, &events)
            .expect("shape drawable with solid color should parse");

        assert_eq!(shape, ResolvedShapeDrawable::rectangle(0x1f00_0000));
    }

    // cite: frameworks-base GradientDrawable.java#OVAL, updateStateFromTypedArray, updateGradientDrawableStroke
    #[test]
    fn parses_oval_shape_drawable_with_stroke() {
        let events = vec![
            XmlEvent::Start(XmlStartElement {
                name: "shape".to_owned(),
                namespace: None,
                attributes: vec![XmlAttribute {
                    name: "shape".to_owned(),
                    namespace: None,
                    value: XmlValue::Integer(1),
                }],
            }),
            XmlEvent::Start(XmlStartElement {
                name: "solid".to_owned(),
                namespace: None,
                attributes: vec![XmlAttribute {
                    name: "color".to_owned(),
                    namespace: None,
                    value: XmlValue::Color(0xff1a_73e8),
                }],
            }),
            XmlEvent::Start(XmlStartElement {
                name: "stroke".to_owned(),
                namespace: None,
                attributes: vec![
                    XmlAttribute {
                        name: "color".to_owned(),
                        namespace: None,
                        value: XmlValue::Color(0xffff_ffff),
                    },
                    XmlAttribute {
                        name: "width".to_owned(),
                        namespace: None,
                        value: XmlValue::Integer(2),
                    },
                ],
            }),
        ];

        let theme = default_theme();
        let context = DrawableResolutionContext {
            resources: &[],
            table: None,
            theme: &theme,
            apk: None,
        };
        let shape = parse_android_shape_drawable(&context, &events)
            .expect("oval shape drawable should parse");

        assert_eq!(shape.solid_color, 0xff1a_73e8);
        assert_eq!(shape.shape, ResolvedShapeKind::Oval);
        assert_eq!(shape.stroke_color, Some(0xffff_ffff));
        assert_eq!(shape.stroke_width, 2.0);
    }
}
