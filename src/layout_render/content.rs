use super::*;

pub(crate) fn node_text(node: &ViewNode) -> Option<String> {
    let text = attribute_value(node, "text")?;

    Some(text.to_owned())
}

pub(crate) fn node_render_content(
    node: &ViewNode,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
) -> Result<Option<NodeRenderContent>> {
    let mut cache = LayoutResolutionCache::default();
    node_render_content_cached(node, resources, theme, &mut cache)
}

pub(crate) fn node_render_content_cached(
    node: &ViewNode,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
) -> Result<Option<NodeRenderContent>> {
    // cite: frameworks-base View.java#draw, drawBackground
    let background_corner_radius =
        dimension_attribute(node, "aesopfenestraBackgroundCornerRadius").unwrap_or(0);
    let background_border_color = node_color_attribute_cached(
        node,
        resources,
        theme,
        cache,
        &["aesopfenestraBackgroundBorderColor"],
        DrawableBackgroundTintHandling::SkipWhenDrawableBacked,
    )?;
    let background_border_width =
        dimension_attribute(node, "aesopfenestraBackgroundBorderWidth").unwrap_or(0);
    // cite: frameworks-base TextView.java#readTextAppearance, setRawTextSize
    let text_size = dimension_attribute(node, "textSize");
    let text_padding = compound_padding_edges(node);

    if let Some(text) = node_text(node) {
        return Ok(Some(NodeRenderContent {
            text,
            drawable_resource_id: compound_drawable_resource_id(node),
            drawable_padding: dimension_attribute(node, "drawablePadding").unwrap_or(0),
            drawable_tint: drawable_tint(node),
            drawable_center_inside: false,
            text_size,
            text_padding_left: text_padding.left,
            text_padding_right: text_padding.right,
            text_color: node_text_color_cached(node, resources, theme, cache)?,
            background_color: node_background_color_cached(node, resources, theme, cache)?,
            background_corner_radius,
            background_border_color,
            background_border_width,
            elevation_px: 0,
        }));
    }

    if attribute(node, SURFACE_VIEW_ATTR).is_some() {
        return Ok(Some(NodeRenderContent {
            text: String::new(),
            drawable_resource_id: None,
            drawable_padding: 0,
            drawable_tint: None,
            drawable_center_inside: false,
            text_size: None,
            text_padding_left: 0,
            text_padding_right: 0,
            text_color: None,
            background_color: None,
            background_corner_radius,
            background_border_color,
            background_border_width,
            elevation_px: 0,
        }));
    }

    if is_text_view_node(node) && node_id(node).is_some() {
        return Ok(Some(NodeRenderContent {
            text: String::new(),
            drawable_resource_id: compound_drawable_resource_id(node),
            drawable_padding: dimension_attribute(node, "drawablePadding").unwrap_or(0),
            drawable_tint: drawable_tint(node),
            drawable_center_inside: false,
            text_size,
            text_padding_left: text_padding.left,
            text_padding_right: text_padding.right,
            text_color: node_text_color_cached(node, resources, theme, cache)?,
            background_color: node_background_color_cached(node, resources, theme, cache)?,
            background_corner_radius,
            background_border_color,
            background_border_width,
            elevation_px: 0,
        }));
    }

    if is_renderable_image_button(node) {
        let is_fab = is_floating_action_button_node(node);
        let effective_corner_radius = if is_fab && background_corner_radius == 0 {
            floating_action_button_size(node) / 2
        } else {
            background_corner_radius
        };
        let effective_elevation = if is_fab {
            dimension_attribute(node, "elevation").unwrap_or(6)
        } else {
            0
        };
        if let Some(drawable_resource_id) = image_drawable_resource_id_with_table(
            node,
            resources,
            cache.table.as_deref(),
            content_resource_config(theme),
        )? {
            return Ok(Some(NodeRenderContent {
                text: String::new(),
                drawable_resource_id: Some(drawable_resource_id),
                drawable_padding: 0,
                drawable_tint: drawable_tint(node),
                drawable_center_inside: image_center_inside(node),
                text_size: None,
                text_padding_left: text_padding.left,
                text_padding_right: text_padding.right,
                text_color: node_text_color_cached(node, resources, theme, cache)?,
                background_color: node_background_color_cached(node, resources, theme, cache)?,
                background_corner_radius: effective_corner_radius,
                background_border_color,
                background_border_width,
                elevation_px: effective_elevation,
            }));
        }

        return Ok(Some(NodeRenderContent {
            text: image_button_placeholder(node).to_owned(),
            drawable_resource_id: None,
            drawable_padding: 0,
            drawable_tint: None,
            drawable_center_inside: false,
            text_size: None,
            text_padding_left: text_padding.left,
            text_padding_right: text_padding.right,
            text_color: node_text_color_cached(node, resources, theme, cache)?,
            background_color: node_background_color_cached(node, resources, theme, cache)?,
            background_corner_radius: effective_corner_radius,
            background_border_color,
            background_border_width,
            elevation_px: effective_elevation,
        }));
    }

    if is_renderable_image_view(node) {
        return Ok(Some(NodeRenderContent {
            text: String::new(),
            drawable_resource_id: image_drawable_resource_id_with_table(
                node,
                resources,
                cache.table.as_deref(),
                content_resource_config(theme),
            )?,
            drawable_padding: 0,
            drawable_tint: drawable_tint(node),
            drawable_center_inside: image_center_inside(node),
            text_size: None,
            text_padding_left: text_padding.left,
            text_padding_right: text_padding.right,
            text_color: node_text_color_cached(node, resources, theme, cache)?,
            background_color: node_background_color_cached(node, resources, theme, cache)?,
            background_corner_radius,
            background_border_color,
            background_border_width,
            elevation_px: 0,
        }));
    }

    if let Some(background_color) =
        node_container_background_color_cached(node, resources, theme, cache)?
    {
        return Ok(Some(NodeRenderContent {
            text: String::new(),
            drawable_resource_id: None,
            drawable_padding: 0,
            drawable_tint: None,
            drawable_center_inside: false,
            text_size: None,
            text_padding_left: text_padding.left,
            text_padding_right: text_padding.right,
            text_color: None,
            background_color: Some(background_color),
            background_corner_radius,
            background_border_color,
            background_border_width,
            // cite: frameworks-base View.java#setElevation, View_elevation
            elevation_px: dimension_attribute(node, "elevation").unwrap_or(0),
        }));
    }

    Ok(None)
}

pub(crate) fn text_element_kind(node: &ViewNode) -> LayoutTextKind {
    if is_button_node(node) {
        return LayoutTextKind::Button;
    }
    if attribute(node, SURFACE_VIEW_ATTR).is_some() {
        return LayoutTextKind::Surface;
    }

    LayoutTextKind::Label
}

pub(crate) fn node_on_click(node: &ViewNode) -> Option<String> {
    attribute_value(node, "onClick").map(str::to_owned)
}

pub(crate) fn is_button_node(node: &ViewNode) -> bool {
    node.name.ends_with("Button") && !node.name.ends_with("RadioButton")
}

pub(crate) fn is_floating_action_button_node(node: &ViewNode) -> bool {
    node.name.ends_with("FloatingActionButton")
        && !node.name.ends_with("ExtendedFloatingActionButton")
}

// cite: frameworks-base ImageView.java#setScaleType, CENTER_INSIDE
fn image_center_inside(node: &ViewNode) -> bool {
    is_floating_action_button_node(node) || matches!(int_attribute(node, "scaleType"), Some(5 | 7))
}

// cite: frameworks-base ImageButton.java#ImageButton
pub(crate) fn is_image_button_node(node: &ViewNode) -> bool {
    node.name.ends_with("ImageButton") || is_floating_action_button_node(node)
}

fn is_color_backed_button_node(node: &ViewNode) -> bool {
    is_button_node(node) && !node.name.ends_with("ImageButton")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DrawableBackgroundTintHandling {
    PaintAsBackground,
    SkipWhenDrawableBacked,
}

pub(crate) fn is_edit_text_node(node: &ViewNode) -> bool {
    node.name.ends_with("EditText")
}

pub(crate) fn is_text_view_node(node: &ViewNode) -> bool {
    if is_image_button_node(node) {
        return false;
    }

    node.name.ends_with("TextView")
        || node.name.ends_with("EditText")
        || is_button_node(node)
        || node.name.ends_with("CheckBox")
        || node.name.ends_with("RadioButton")
        || is_switch_node(node)
        || node.name.ends_with("CheckedTextView")
}

fn is_switch_node(node: &ViewNode) -> bool {
    node.name.ends_with("Switch") || node.name.ends_with("SwitchCompat")
}

pub(crate) const SWITCH_WIDTH: u32 = 42;
pub(crate) const CHOICE_MARK_SIZE: u32 = 32;

// cite: frameworks-base Switch.java#onDraw
// cite: frameworks-base CompoundButton.java#onDraw
// cite: frameworks-base CheckedTextView.java#onDraw
// cite: frameworks-base attrs.xml#listChoiceIndicatorSingle, listChoiceIndicatorMultiple
pub(crate) fn node_accessory(node: &ViewNode) -> Option<crate::ui::ActivityTextAccessory> {
    use crate::ui::ActivityTextAccessory;
    const LIST_CHOICE_INDICATOR_SINGLE: u32 = 0x0101_0219;
    const LIST_CHOICE_INDICATOR_MULTIPLE: u32 = 0x0101_021a;

    let checked = bool_attribute(node, "checked");
    if is_switch_node(node) {
        return Some(ActivityTextAccessory::Switch { checked });
    }
    let start = padding_edges(node).left;
    if node.name.ends_with("RadioButton") {
        return Some(ActivityTextAccessory::Radio { checked, start });
    }
    if node.name.ends_with("CheckBox") {
        return Some(ActivityTextAccessory::CheckBox { checked, start });
    }
    if !node.name.ends_with("CheckedTextView") {
        return None;
    }
    [
        "drawableStartCompat",
        "drawableLeftCompat",
        "drawableStart",
        "drawableLeft",
    ]
    .into_iter()
    .find_map(|name| match attribute(node, name)?.typed_value {
        XmlValue::AttributeReference(LIST_CHOICE_INDICATOR_SINGLE) => {
            Some(ActivityTextAccessory::Radio { checked, start })
        }
        XmlValue::AttributeReference(LIST_CHOICE_INDICATOR_MULTIPLE) => {
            Some(ActivityTextAccessory::CheckBox { checked, start })
        }
        _ => None,
    })
}

// cite: frameworks-base TextView.java#getCompoundPaddingLeft, getCompoundPaddingRight
// cite: frameworks-base CompoundButton.java#getCompoundPaddingLeft
// cite: frameworks-base Switch.java#getCompoundPaddingRight
pub(crate) fn compound_padding_edges(node: &ViewNode) -> Edges {
    use crate::ui::ActivityTextAccessory;

    let mut padding = padding_edges(node);
    match node_accessory(node) {
        Some(ActivityTextAccessory::Switch { .. }) => padding.right += SWITCH_WIDTH,
        Some(ActivityTextAccessory::Radio { .. } | ActivityTextAccessory::CheckBox { .. }) => {
            padding.left +=
                CHOICE_MARK_SIZE + dimension_attribute(node, "drawablePadding").unwrap_or(0);
        }
        Some(ActivityTextAccessory::ListValue) | None => {}
    }
    padding
}

pub(crate) fn is_renderable_image_button(node: &ViewNode) -> bool {
    is_image_button_node(node)
        && (node_id(node).is_some()
            || node_on_click(node).is_some()
            || attribute_value(node, "src").is_some()
            || attribute_value(node, "srcCompat").is_some())
}

pub(crate) fn is_renderable_image_view(node: &ViewNode) -> bool {
    node.name.ends_with("ImageView")
        && (node_id(node).is_some()
            || attribute_value(node, "src").is_some()
            || attribute_value(node, "srcCompat").is_some())
}

pub(crate) fn is_renderable_image(node: &ViewNode) -> bool {
    is_renderable_image_button(node) || is_renderable_image_view(node)
}

pub(crate) fn image_button_placeholder(_node: &ViewNode) -> &'static str {
    "..."
}

fn content_resource_config(
    theme: Option<&LayoutTheme>,
) -> resource_table::ResourceResolutionConfig {
    theme.map(|theme| theme.config).unwrap_or_default()
}

pub(crate) fn image_resource_id_without_type_check(node: &ViewNode) -> Option<u32> {
    reference_attribute(node, "srcCompat")
        .or_else(|| reference_attribute(node, "src"))
        .or_else(|| reference_attribute(node, "background"))
}

#[cfg(test)]
pub(crate) fn image_drawable_resource_id(
    node: &ViewNode,
    resources: Option<&[u8]>,
    config: resource_table::ResourceResolutionConfig,
) -> Result<Option<u32>> {
    image_drawable_resource_id_with_table(node, resources, None, config)
}

pub(crate) fn image_drawable_resource_id_with_table(
    node: &ViewNode,
    resources: Option<&[u8]>,
    table: Option<&resource_table::ResourceTable>,
    config: resource_table::ResourceResolutionConfig,
) -> Result<Option<u32>> {
    if let Some(resource_id) =
        reference_attribute(node, "srcCompat").or_else(|| reference_attribute(node, "src"))
    {
        return Ok(Some(resource_id));
    }

    background_drawable_resource_id_with_table(node, resources, table, config)
}

fn background_drawable_resource_id_with_table(
    node: &ViewNode,
    resources: Option<&[u8]>,
    table: Option<&resource_table::ResourceTable>,
    config: resource_table::ResourceResolutionConfig,
) -> Result<Option<u32>> {
    let Some(resource_id) = reference_attribute(node, "background") else {
        return Ok(None);
    };
    let Some(resources) = resources else {
        return Ok(Some(resource_id));
    };

    if is_drawable_file_resource_with_table(resources, table, resource_id, config)? {
        return Ok(Some(resource_id));
    }

    Ok(None)
}

#[cfg(test)]
pub(crate) fn is_drawable_file_resource(
    resources: &[u8],
    resource_id: u32,
    config: resource_table::ResourceResolutionConfig,
) -> Result<bool> {
    is_drawable_file_resource_with_table(resources, None, resource_id, config)
}

fn is_drawable_file_resource_with_table(
    resources: &[u8],
    table: Option<&resource_table::ResourceTable>,
    resource_id: u32,
    config: resource_table::ResourceResolutionConfig,
) -> Result<bool> {
    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource
    let resource = match table {
        Some(table) => table.resolve_value_references_for_config(resource_id, config)?,
        None => resource_table::resolve_resource_value_references_for_config(
            resources,
            resource_id,
            config,
        )?,
    };
    let Some(resource) = resource else {
        return Ok(false);
    };

    Ok(matches!(resource.type_name.as_str(), "drawable" | "mipmap")
        && matches!(resource.value, resource_table::ResourcePrimitive::String(_)))
}

pub(crate) fn compound_drawable_resource_id(node: &ViewNode) -> Option<u32> {
    reference_attribute(node, "drawableStartCompat")
        .or_else(|| reference_attribute(node, "drawableLeftCompat"))
        .or_else(|| reference_attribute(node, "drawableStart"))
        .or_else(|| reference_attribute(node, "drawableLeft"))
}

pub(crate) fn drawable_tint(node: &ViewNode) -> Option<LayoutDrawableTint> {
    tint_attribute(node, "tint")
        .or_else(|| tint_attribute(node, "imageTint"))
        .or_else(|| tint_attribute(node, "color"))
}

pub(crate) fn tint_attribute(node: &ViewNode, name: &str) -> Option<LayoutDrawableTint> {
    let attribute = attribute(node, name)?;

    match attribute.typed_value {
        XmlValue::Color(value) | XmlValue::Hex(value) => Some(LayoutDrawableTint::Color(value)),
        XmlValue::Integer(value) => Some(LayoutDrawableTint::Color(value as u32)),
        XmlValue::Reference(0) => None,
        XmlValue::Reference(resource_id) => Some(LayoutDrawableTint::Resource(resource_id)),
        XmlValue::AttributeReference(attribute_id) => {
            Some(LayoutDrawableTint::Attribute(attribute_id))
        }
        _ => None,
    }
}

pub(crate) fn node_text_color_cached(
    node: &ViewNode,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
) -> Result<Option<u32>> {
    node_color_attribute_cached(
        node,
        resources,
        theme,
        cache,
        &["textColor", "color"],
        DrawableBackgroundTintHandling::SkipWhenDrawableBacked,
    )
}

pub(crate) fn node_background_color_cached(
    node: &ViewNode,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
) -> Result<Option<u32>> {
    if is_color_backed_button_node(node) {
        return node_color_attribute_cached(
            node,
            resources,
            theme,
            cache,
            &["backgroundTint", "background", "color"],
            DrawableBackgroundTintHandling::PaintAsBackground,
        );
    }

    node_color_attribute_cached(
        node,
        resources,
        theme,
        cache,
        &["backgroundTint", "background"],
        DrawableBackgroundTintHandling::SkipWhenDrawableBacked,
    )
}

pub(crate) fn node_container_background_color_cached(
    node: &ViewNode,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
) -> Result<Option<u32>> {
    node_color_attribute_cached(
        node,
        resources,
        theme,
        cache,
        &["background", "backgroundTint"],
        DrawableBackgroundTintHandling::SkipWhenDrawableBacked,
    )
}

fn node_color_attribute_cached(
    node: &ViewNode,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    names: &[&str],
    drawable_background_tint_handling: DrawableBackgroundTintHandling,
) -> Result<Option<u32>> {
    let Some(resources) = resources else {
        return Ok(None);
    };

    let style_resource_id = node_style_resource_id(node, resources, theme, cache);

    for name in names {
        if let Some(attribute) = attribute(node, name) {
            if *name == "backgroundTint"
                && drawable_background_tint_handling
                    == DrawableBackgroundTintHandling::SkipWhenDrawableBacked
                && node_has_drawable_background_cached(
                    node,
                    resources,
                    theme,
                    cache,
                    style_resource_id,
                )?
            {
                continue;
            }
            if *name == "background"
                && xml_value_is_drawable_reference(resources, theme, cache, &attribute.typed_value)?
            {
                continue;
            }
            if let Some(color) =
                resolve_xml_color_value_cached(resources, theme, cache, &attribute.typed_value)?
            {
                return Ok(Some(color));
            }
        }
    }

    let Some(style_resource_id) = style_resource_id else {
        return Ok(None);
    };

    for name in names {
        if *name == "backgroundTint"
            && drawable_background_tint_handling
                == DrawableBackgroundTintHandling::SkipWhenDrawableBacked
            && style_has_drawable_background(resources, theme, cache, style_resource_id)?
        {
            continue;
        }
        let paint_drawable_background_tint =
            drawable_background_tint_handling == DrawableBackgroundTintHandling::PaintAsBackground;
        if let Some(color) = resolve_style_color_attribute_cached(
            resources,
            theme,
            cache,
            style_resource_id,
            name,
            paint_drawable_background_tint,
        )? {
            return Ok(Some(color));
        }
    }

    Ok(None)
}

fn node_has_drawable_background_cached(
    node: &ViewNode,
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    style_resource_id: Option<u32>,
) -> Result<bool> {
    if let Some(background) = attribute(node, "background") {
        if xml_value_is_drawable_reference(resources, theme, cache, &background.typed_value)? {
            return Ok(true);
        }
    }

    let Some(style_resource_id) = style_resource_id else {
        return Ok(false);
    };

    style_has_drawable_background(resources, theme, cache, style_resource_id)
}

fn xml_value_is_drawable_reference(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    value: &XmlValue,
) -> Result<bool> {
    let Some(theme) = theme else {
        return xml_resource_value_is_drawable_reference(resources, theme, cache, value);
    };

    match value {
        XmlValue::AttributeReference(attribute_id) => {
            // cite: frameworks-base themes_material.xml#selectableItemBackground, selectableItemBackgroundBorderless
            if crate::android_framework::is_framework_drawable_theme_attribute(*attribute_id) {
                return Ok(true);
            }
            let Some(primitive) =
                resolve_layout_theme_attribute_cached(resources, theme, cache, *attribute_id)
            else {
                return Ok(false);
            };
            primitive_is_drawable_reference(resources, theme, cache, &primitive)
        }
        _ => xml_resource_value_is_drawable_reference(resources, Some(theme), cache, value),
    }
}

fn xml_resource_value_is_drawable_reference(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    value: &XmlValue,
) -> Result<bool> {
    let XmlValue::Reference(resource_id) = value else {
        return Ok(false);
    };

    resource_id_is_drawable_reference(resources, theme, cache, *resource_id)
}

pub(crate) fn layout_text_kind_name(kind: LayoutTextKind) -> &'static str {
    match kind {
        LayoutTextKind::Label => "label",
        LayoutTextKind::Button => "button",
        LayoutTextKind::Surface => "surface",
    }
}

pub(crate) fn attribute_value<'a>(node: &'a ViewNode, name: &str) -> Option<&'a str> {
    node.attributes
        .iter()
        .find(|attribute| attribute.name == name)
        .map(|attribute| attribute.value.as_str())
}

pub(crate) fn node_id(node: &ViewNode) -> Option<u32> {
    reference_attribute(node, "id")
}

// cite: frameworks-base ResourceTypes.h#Res_value
pub(crate) fn reference_attribute(node: &ViewNode, name: &str) -> Option<u32> {
    attribute(node, name)
        .and_then(|attribute| attribute.reference)
        .filter(|&id| id != 0)
}

pub(crate) fn bool_attribute(node: &ViewNode, name: &str) -> bool {
    let Some(attribute) = attribute(node, name) else {
        return false;
    };

    match &attribute.typed_value {
        XmlValue::Boolean(value) => *value,
        XmlValue::Integer(value) => *value != 0,
        XmlValue::Hex(value) => *value != 0,
        XmlValue::String(value) if value == "true" => true,
        XmlValue::String(value) if value == "false" => false,
        _ => false,
    }
}

pub(crate) fn int_attribute(node: &ViewNode, name: &str) -> Option<i32> {
    let attribute = attribute(node, name)?;

    match &attribute.typed_value {
        XmlValue::Integer(value) => Some(*value),
        XmlValue::Hex(value) => Some(*value as i32),
        XmlValue::Boolean(value) => Some(i32::from(*value)),
        XmlValue::String(value) => value.parse::<i32>().ok(),
        _ => None,
    }
}

pub(crate) fn float_attribute(node: &ViewNode, name: &str) -> Option<f32> {
    let attribute = attribute(node, name)?;

    match &attribute.typed_value {
        XmlValue::Float(value) => Some(f32::from_bits(*value)),
        XmlValue::Fraction(value) => Some(complex_to_float(*value)),
        XmlValue::Integer(value) => Some(*value as f32),
        XmlValue::Hex(value) => Some(*value as f32),
        XmlValue::String(value) => value.parse::<f32>().ok(),
        _ => None,
    }
}

pub(crate) fn dimension_attribute(node: &ViewNode, name: &str) -> Option<u32> {
    let value = signed_dimension_attribute(node, name)?;

    if value < 0 {
        return None;
    }

    Some(value as u32)
}

pub(crate) fn signed_dimension_attribute(node: &ViewNode, name: &str) -> Option<i32> {
    let attribute = attribute(node, name)?;

    match &attribute.typed_value {
        XmlValue::Integer(value) => Some(*value),
        XmlValue::Hex(value) => Some(*value as i32),
        XmlValue::Dimension(value) => Some(complex_dimension_to_px(*value)),
        XmlValue::String(value) if value == "match_parent" || value == "fill_parent" => {
            Some(MATCH_PARENT)
        }
        XmlValue::String(value) if value == "wrap_content" => Some(WRAP_CONTENT),
        XmlValue::String(value) => value.parse::<i32>().ok(),
        _ => None,
    }
}

pub(crate) fn attribute<'a>(node: &'a ViewNode, name: &str) -> Option<&'a ViewAttribute> {
    node.attributes
        .iter()
        .find(|attribute| attribute.name == name)
}

pub(crate) fn complex_dimension_to_px(value: u32) -> i32 {
    let float_value = complex_to_float(value);
    let unit = value & 0x0f;
    let pixels = match unit {
        0 => float_value,
        1 | 2 => float_value,
        3 => float_value * 160.0 / 72.0,
        4 => float_value * 160.0,
        5 => float_value * 160.0 / 25.4,
        _ => float_value,
    };

    pixels.round() as i32
}

pub(crate) fn complex_to_float(value: u32) -> f32 {
    crate::resource_table::complex_to_float(value)
}

pub(crate) fn first_start_element_name(events: &[XmlEvent]) -> Option<&str> {
    events.iter().find_map(|event| match event {
        XmlEvent::Start(element) => Some(element.name.as_str()),
        XmlEvent::End(_) => None,
    })
}

pub(crate) fn start_element_names(events: &[XmlEvent], limit: usize) -> Vec<String> {
    let mut names = Vec::new();

    for event in events {
        let XmlEvent::Start(element) = event else {
            continue;
        };

        names.push(element.name.clone());

        if names.len() == limit {
            break;
        }
    }

    if names.is_empty() {
        names.push("none".to_owned());
    }

    names
}
