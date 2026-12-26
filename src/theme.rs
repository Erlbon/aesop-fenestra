use std::collections::{BTreeMap, BTreeSet};

use crate::android_framework;
use crate::error::{FenestraError, Result};
use crate::resource_table;

const MAX_RESOURCE_REFERENCE_COUNT: usize = 20;
const MAX_THEME_ATTRIBUTE_REFERENCE_COUNT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutTheme {
    pub styles: Vec<LayoutThemeStyle>,
    pub config: resource_table::ResourceResolutionConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutThemeStyle {
    pub resource_id: u32,
    pub force: bool,
}

#[derive(Default)]
pub(crate) struct ThemeResolutionCache {
    pub(crate) table: Option<std::sync::Arc<resource_table::ResourceTable>>,
    pub(crate) attr_resource_ids: BTreeMap<String, Option<u32>>,
    pub(crate) resource_values: BTreeMap<u32, Option<resource_table::ResourceValue>>,
    pub(crate) style_attributes: BTreeMap<(u32, u32), Option<resource_table::ResourcePrimitive>>,
}

impl ThemeResolutionCache {
    pub(crate) fn with_table(table: std::sync::Arc<resource_table::ResourceTable>) -> Self {
        Self {
            table: Some(table),
            ..Self::default()
        }
    }
}

// cite: androidx AppCompatDelegateImpl.java#createSubDecor
// cite: frameworks-base PhoneWindow.java#generateLayout
// cite: frameworks-base themes.xml#windowActionBar, windowNoTitle
pub(crate) fn theme_has_decor_action_bar(resources: &[u8], theme: &LayoutTheme) -> bool {
    let mut cache = ThemeResolutionCache::default();
    theme_has_decor_action_bar_cached(resources, theme, &mut cache)
}

pub(crate) fn theme_has_decor_action_bar_from_table(
    table: &std::sync::Arc<resource_table::ResourceTable>,
    theme: &LayoutTheme,
) -> bool {
    let mut cache = ThemeResolutionCache::with_table(std::sync::Arc::clone(table));
    theme_has_decor_action_bar_cached(table.bytes(), theme, &mut cache)
}

fn theme_has_decor_action_bar_cached(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
) -> bool {
    let framework_default = theme.styles.iter().find_map(|style| {
        theme_parent_chain(resources, theme, cache, style.resource_id)
            .into_iter()
            .find_map(android_framework::framework_theme_has_decor_action_bar)
    });

    let window_action_bar = theme_bool_attribute(resources, theme, cache, "windowActionBar")
        .or(framework_default)
        .unwrap_or(false);
    let window_no_title =
        theme_bool_attribute(resources, theme, cache, "windowNoTitle").unwrap_or(false);

    window_action_bar && !window_no_title
}

// cite: frameworks-base ActivityInfo.java#isTranslucentOrFloating
pub(crate) fn theme_is_translucent_or_floating(
    table: Option<&std::sync::Arc<resource_table::ResourceTable>>,
    theme: &LayoutTheme,
) -> bool {
    let mut cache = ThemeResolutionCache {
        table: table.cloned(),
        ..ThemeResolutionCache::default()
    };
    let resources = table.map_or(&[][..], |table| table.bytes());
    let mut has = |attribute, framework_default: fn(u32) -> bool| {
        theme_bool_attribute(resources, theme, &mut cache, attribute).unwrap_or_else(|| {
            theme.styles.iter().any(|style| {
                theme_parent_chain(resources, theme, &mut cache, style.resource_id)
                    .into_iter()
                    .any(framework_default)
            })
        })
    };
    has(
        "windowIsTranslucent",
        android_framework::is_translucent_window_theme,
    ) || has(
        "windowIsFloating",
        android_framework::is_floating_window_theme,
    )
}

pub(crate) fn theme_parent_chain(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
    style_id: u32,
) -> Vec<u32> {
    let mut chain = Vec::new();
    let mut current = style_id;
    for _ in 0..24 {
        if current == 0 || chain.contains(&current) {
            break;
        }
        chain.push(current);
        let Ok(Some(resource)) =
            resolve_layout_resource_value_cached(resources, Some(theme), cache, current)
        else {
            break;
        };
        let resource_table::ResourcePrimitive::Bag(bag) = resource.value else {
            break;
        };
        let Some(parent) = bag.parent else {
            break;
        };
        current = parent;
    }
    chain
}

fn theme_bool_attribute(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
    name: &str,
) -> Option<bool> {
    let attribute_id = layout_attr_resource_id_cached(resources, cache, name).ok()??;
    match resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)? {
        resource_table::ResourcePrimitive::Boolean(value) => Some(value),
        resource_table::ResourcePrimitive::Integer(value) => Some(value != 0),
        _ => None,
    }
}

pub(crate) fn resolve_layout_resource_value(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    resource_id: u32,
) -> Result<Option<resource_table::ResourceValue>> {
    if let Some(theme) = theme {
        return resource_table::resolve_resource_value_for_config(
            resources,
            resource_id,
            theme.config,
        );
    }

    resource_table::resolve_resource_value(resources, resource_id)
}

pub(crate) fn resolve_layout_resource_value_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut ThemeResolutionCache,
    resource_id: u32,
) -> Result<Option<resource_table::ResourceValue>> {
    if let Some(value) = cache.resource_values.get(&resource_id) {
        return Ok(value.clone());
    }

    let value = if let Some(table) = cache.table.as_deref() {
        let config = theme.map(|theme| theme.config).unwrap_or_default();
        table.resolve_value_for_config(resource_id, config)?
    } else {
        resolve_layout_resource_value(resources, theme, resource_id)?
    };
    cache.resource_values.insert(resource_id, value.clone());

    Ok(value)
}

pub(crate) fn resolve_layout_theme_color_attribute(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    attribute_id: u32,
) -> Result<u32> {
    let mut cache = ThemeResolutionCache::default();
    resolve_layout_theme_color_attribute_cached(resources, theme, &mut cache, attribute_id)
}

pub(crate) fn resolve_layout_theme_color_attribute_from_table(
    table: &std::sync::Arc<resource_table::ResourceTable>,
    theme: Option<&LayoutTheme>,
    attribute_id: u32,
) -> Result<u32> {
    let mut cache = ThemeResolutionCache::with_table(std::sync::Arc::clone(table));
    resolve_layout_theme_color_attribute_cached(table.bytes(), theme, &mut cache, attribute_id)
}

pub(crate) fn resolve_layout_theme_color_attribute_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut ThemeResolutionCache,
    attribute_id: u32,
) -> Result<u32> {
    let Some(theme) = theme else {
        return Err(FenestraError::new(format!(
            "layout color attribute 0x{attribute_id:08x} needs an active theme"
        )));
    };
    if let Some(primitive) =
        resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)
    {
        return resolve_layout_color_primitive_cached(
            resources,
            theme,
            cache,
            attribute_id,
            primitive,
            0,
        );
    }
    if let Some(color) =
        resolve_framework_theme_color_attribute(resources, theme, cache, attribute_id)
    {
        return Ok(color);
    }

    Err(FenestraError::new(format!(
        "layout color attribute 0x{attribute_id:08x} was not found in active theme"
    )))
}

// cite: frameworks-base themes_material.xml#textColorPrimary, textColorSecondary, windowBackground
// cite: frameworks-base AssetManager2.cpp#Theme::ApplyStyle
pub(crate) fn resolve_framework_theme_color_attribute(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
    attribute_id: u32,
) -> Option<u32> {
    let mut resolved = None;
    for style in &theme.styles {
        if resolved.is_some() && !style.force {
            continue;
        }
        let color = theme_parent_chain(resources, theme, cache, style.resource_id)
            .into_iter()
            .find_map(|parent_id| {
                crate::android_framework::framework_theme_color_attribute(parent_id, attribute_id)
            });
        if color.is_some() {
            resolved = color;
        }
    }
    resolved
}

pub(crate) fn resolve_layout_color_primitive_cached(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
    attribute_id: u32,
    primitive: resource_table::ResourcePrimitive,
    depth: usize,
) -> Result<u32> {
    // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
    if depth > MAX_THEME_ATTRIBUTE_REFERENCE_COUNT {
        return Err(FenestraError::new(format!(
            "layout color attribute 0x{attribute_id:08x} reference depth exceeded"
        )));
    }

    match primitive {
        resource_table::ResourcePrimitive::Color(value)
        | resource_table::ResourcePrimitive::Hex(value) => Ok(value),
        resource_table::ResourcePrimitive::Integer(value) => Ok(value as u32),
        resource_table::ResourcePrimitive::Reference(resource_id) => {
            resolve_layout_color_resource_inner(resources, Some(theme), cache, resource_id)
        }
        resource_table::ResourcePrimitive::Attribute(next_attribute_id) => {
            if let Some(value) =
                resolve_layout_theme_attribute_cached(resources, theme, cache, next_attribute_id)
            {
                return resolve_layout_color_primitive_cached(
                    resources,
                    theme,
                    cache,
                    next_attribute_id,
                    value,
                    depth + 1,
                );
            }
            if let Some(color) =
                resolve_framework_theme_color_attribute(resources, theme, cache, next_attribute_id)
            {
                return Ok(color);
            }
            Err(FenestraError::new(format!(
                "layout color attribute 0x{attribute_id:08x} references missing attribute 0x{next_attribute_id:08x}"
            )))
        }
        value => Err(FenestraError::new(format!(
            "layout color attribute 0x{attribute_id:08x} has unsupported value {value:?}"
        ))),
    }
}

pub(crate) fn resolve_layout_color_resource_inner(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut ThemeResolutionCache,
    resource_id: u32,
) -> Result<u32> {
    let config = theme.map(|theme| theme.config).unwrap_or_default();
    match resolve_layout_color_resource_primitive(
        resources,
        cache.table.as_deref(),
        resource_id,
        config,
    )? {
        resource_table::ResourcePrimitive::Color(value)
        | resource_table::ResourcePrimitive::Hex(value) => Ok(value),
        resource_table::ResourcePrimitive::Integer(value) => Ok(value as u32),
        resource_table::ResourcePrimitive::Attribute(attribute_id) => {
            resolve_layout_theme_color_attribute_cached(resources, theme, cache, attribute_id)
        }
        value => Err(FenestraError::new(format!(
            "layout color resource 0x{resource_id:08x} has unsupported value {value:?}"
        ))),
    }
}

fn resolve_layout_color_resource_primitive(
    resources: &[u8],
    table: Option<&resource_table::ResourceTable>,
    resource_id: u32,
    config: resource_table::ResourceResolutionConfig,
) -> Result<resource_table::ResourcePrimitive> {
    let mut current_id = resource_id;
    let mut reference_count = 0;
    let mut visited = BTreeSet::new();

    loop {
        if !visited.insert(current_id) {
            return Err(FenestraError::new(format!(
                "layout color resource reference cycle reached 0x{current_id:08x} from 0x{resource_id:08x}"
            )));
        }
        if let Some(value) = android_framework::color_resource(current_id) {
            return Ok(resource_table::ResourcePrimitive::Color(value));
        }

        // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource, ResTable::resolveReference
        let resource = match table {
            Some(table) => table.resolve_value_for_config(current_id, config)?,
            None => {
                resource_table::resolve_resource_value_for_config(resources, current_id, config)?
            }
        };
        let Some(resource) = resource else {
            if reference_count == 0 {
                return Err(FenestraError::new(format!(
                    "layout color resource 0x{resource_id:08x} was not found"
                )));
            }
            return Err(FenestraError::new(format!(
                "layout color resource 0x{resource_id:08x} references missing resource 0x{current_id:08x}"
            )));
        };

        let next_id = match &resource.value {
            resource_table::ResourcePrimitive::Reference(next_id) => *next_id,
            _ => return Ok(resource.value),
        };
        if next_id == 0 {
            return Ok(resource.value);
        }
        if reference_count == MAX_RESOURCE_REFERENCE_COUNT {
            return Err(FenestraError::new(format!(
                "layout color resource 0x{resource_id:08x} exceeded {MAX_RESOURCE_REFERENCE_COUNT} references"
            )));
        }

        reference_count += 1;
        current_id = next_id;
    }
}

pub(crate) fn resolve_layout_theme_attribute_cached(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
    attribute_id: u32,
) -> Option<resource_table::ResourcePrimitive> {
    let mut resolved = None;

    for style in &theme.styles {
        let value = resolve_layout_style_attribute_cached(
            resources,
            theme,
            cache,
            style.resource_id,
            attribute_id,
            &mut BTreeSet::new(),
        );
        if let Some(value) = value {
            if style.force || resolved.is_none() {
                resolved = Some(value);
            }
        }
    }

    resolved
}

pub(crate) fn resolve_layout_style_attribute_cached(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut ThemeResolutionCache,
    style_resource_id: u32,
    attribute_id: u32,
    visited: &mut BTreeSet<u32>,
) -> Option<resource_table::ResourcePrimitive> {
    if let Some(value) = cache
        .style_attributes
        .get(&(style_resource_id, attribute_id))
        .cloned()
    {
        return value;
    }

    if !visited.insert(style_resource_id) {
        return None;
    }

    let resource =
        resolve_layout_resource_value_cached(resources, Some(theme), cache, style_resource_id)
            .ok()
            .flatten()?;
    let resource_table::ResourcePrimitive::Bag(bag) = resource.value else {
        cache
            .style_attributes
            .insert((style_resource_id, attribute_id), None);
        return None;
    };

    let mut resolved = bag.parent.and_then(|parent| {
        resolve_layout_style_attribute_cached(
            resources,
            theme,
            cache,
            parent,
            attribute_id,
            visited,
        )
    });
    for entry in bag.entries {
        if entry.name == attribute_id {
            resolved = Some(entry.value);
        }
    }

    cache
        .style_attributes
        .insert((style_resource_id, attribute_id), resolved.clone());

    resolved
}

pub(crate) fn layout_attr_resource_id_cached(
    resources: &[u8],
    cache: &mut ThemeResolutionCache,
    name: &str,
) -> Result<Option<u32>> {
    if let Some(resource_id) = android_framework_attr_resource_id(name) {
        return Ok(Some(resource_id));
    }

    if let Some(resource_id) = cache.attr_resource_ids.get(name) {
        return Ok(*resource_id);
    }

    let resource_id = if let Some(table) = cache.table.as_deref() {
        table.find_resource_id("attr", name)?
    } else {
        resource_table::find_resource_id(resources, "attr", name)?
    };
    cache.attr_resource_ids.insert(name.to_owned(), resource_id);

    Ok(resource_id)
}

pub(crate) fn android_framework_attr_resource_id(name: &str) -> Option<u32> {
    match name {
        "background" => Some(0x0101_00d4),
        "color" => Some(0x0101_01a5),
        "textColor" => Some(0x0101_0098),
        "tint" => Some(0x0101_0121),
        "backgroundTint" => Some(0x0101_047d),
        "foreground" => Some(0x0101_0109),
        "foregroundTint" => Some(0x0101_046d),
        "windowIsFloating" => Some(0x0101_0057),
        "windowIsTranslucent" => Some(0x0101_0058),
        "windowBackground" => Some(0x0101_0054),
        "backgroundDimEnabled" => Some(0x0101_021f),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn test_theme_color_resource_table(attribute_id: u32, color: u32) -> Vec<u8> {
    const RES_STRING_POOL_TYPE: u16 = 0x0001;
    const RES_TABLE_TYPE: u16 = 0x0002;
    const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
    const RES_TABLE_TYPE_TYPE: u16 = 0x0201;
    const UTF8_FLAG: u32 = 0x0000_0100;
    const ENTRY_FLAG_COMPLEX: u16 = 0x0001;

    fn push_u16(data: &mut Vec<u8>, value: u16) {
        data.extend(value.to_le_bytes());
    }
    fn push_u32(data: &mut Vec<u8>, value: u32) {
        data.extend(value.to_le_bytes());
    }
    fn string_pool(values: &[&str]) -> Vec<u8> {
        let mut string_data = Vec::new();
        let mut offsets = Vec::new();
        for value in values {
            offsets.push(string_data.len() as u32);
            let length = value.len();
            assert!(length < 0x80);
            string_data.push(length as u8);
            string_data.push(length as u8);
            string_data.extend(value.as_bytes());
            string_data.push(0);
        }
        let header_size = 28usize;
        let strings_start = header_size + values.len() * 4;
        let chunk_size = strings_start + string_data.len();
        let mut pool = Vec::new();
        push_u16(&mut pool, RES_STRING_POOL_TYPE);
        push_u16(&mut pool, header_size as u16);
        push_u32(&mut pool, chunk_size as u32);
        push_u32(&mut pool, values.len() as u32);
        push_u32(&mut pool, 0);
        push_u32(&mut pool, UTF8_FLAG);
        push_u32(&mut pool, strings_start as u32);
        push_u32(&mut pool, 0);
        for offset in offsets {
            push_u32(&mut pool, offset);
        }
        pool.extend(string_data);
        pool
    }

    let global_strings = string_pool(&[]);
    let type_strings = string_pool(&["style"]);
    let key_strings = string_pool(&["AppTheme"]);
    let mut entry_data = Vec::new();
    push_u16(&mut entry_data, 16);
    push_u16(&mut entry_data, ENTRY_FLAG_COMPLEX);
    push_u32(&mut entry_data, 0);
    push_u32(&mut entry_data, 0);
    push_u32(&mut entry_data, 1);
    push_u32(&mut entry_data, attribute_id);
    push_u16(&mut entry_data, 8);
    entry_data.push(0);
    entry_data.push(0x1c);
    push_u32(&mut entry_data, color);

    let entries_start = 24usize;
    let type_chunk_size = entries_start + entry_data.len();
    let mut type_chunk = Vec::new();
    push_u16(&mut type_chunk, RES_TABLE_TYPE_TYPE);
    push_u16(&mut type_chunk, 20);
    push_u32(&mut type_chunk, type_chunk_size as u32);
    type_chunk.push(0x01);
    type_chunk.push(0);
    push_u16(&mut type_chunk, 0);
    push_u32(&mut type_chunk, 1);
    push_u32(&mut type_chunk, entries_start as u32);
    push_u32(&mut type_chunk, 0);
    type_chunk.extend(entry_data);

    let type_strings_offset = 288u32;
    let key_strings_offset = type_strings_offset + type_strings.len() as u32;
    let package_size = 288 + type_strings.len() + key_strings.len() + type_chunk.len();
    let mut package = Vec::new();
    push_u16(&mut package, RES_TABLE_PACKAGE_TYPE);
    push_u16(&mut package, 288);
    push_u32(&mut package, package_size as u32);
    push_u32(&mut package, 0x7f);
    package.extend(vec![0; 256]);
    push_u32(&mut package, type_strings_offset);
    push_u32(&mut package, 0);
    push_u32(&mut package, key_strings_offset);
    push_u32(&mut package, 0);
    push_u32(&mut package, 0);
    package.extend(type_strings);
    package.extend(key_strings);
    package.extend(type_chunk);

    let table_size = 12 + global_strings.len() + package.len();
    let mut table = Vec::new();
    push_u16(&mut table, RES_TABLE_TYPE);
    push_u16(&mut table, 12);
    push_u32(&mut table, table_size as u32);
    push_u32(&mut table, 1);
    table.extend(global_strings);
    table.extend(package);
    table
}
