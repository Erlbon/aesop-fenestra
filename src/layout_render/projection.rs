use super::*;

pub(crate) fn render_text_frame_lines(elements: &[LayoutTextElement]) -> Vec<String> {
    let mut lines = Vec::new();

    for element in elements {
        let Some(frame) = element.frame else {
            continue;
        };
        let id = element
            .view_id
            .map(|view_id| format!(" id=0x{view_id:08x}"))
            .unwrap_or_default();
        let on_click = element
            .on_click
            .as_ref()
            .map(|method| format!(" onClick={method}"))
            .unwrap_or_default();
        let drawable = element
            .drawable
            .as_ref()
            .map(|drawable| format!(" drawable=0x{:08x}:{}", drawable.resource_id, drawable.path))
            .or_else(|| {
                element
                    .drawable_resource_id
                    .map(|resource_id| format!(" drawable=0x{resource_id:08x}"))
            })
            .unwrap_or_default();
        let text_size = element
            .text_size
            .map(|size| format!(" textSize={size}"))
            .unwrap_or_default();
        let text_color = element
            .text_color
            .map(|color| format!(" textColor=0x{color:08x}"))
            .unwrap_or_default();
        let background_color = element
            .background_color
            .map(|color| format!(" backgroundColor=0x{color:08x}"))
            .unwrap_or_default();

        lines.push(format!(
            "{} {:?}{}{}{}{}{}{} frame={}x{}+{}+{}",
            layout_text_kind_name(element.kind),
            element.text,
            id,
            on_click,
            drawable,
            text_size,
            text_color,
            background_color,
            frame.width,
            frame.height,
            frame.x,
            frame.y
        ));
    }

    lines
}

#[cfg(test)]
pub(crate) fn collect_text_elements(
    node: &ViewNode,
    depth: usize,
    frame: LayoutFrame,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    elements: &mut Vec<LayoutTextElement>,
) -> Result<()> {
    let mut cache = LayoutResolutionCache::default();
    collect_text_elements_cached(node, depth, frame, resources, theme, &mut cache, elements)
}

pub(crate) fn collect_text_elements_cached(
    node: &ViewNode,
    depth: usize,
    frame: LayoutFrame,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    elements: &mut Vec<LayoutTextElement>,
) -> Result<()> {
    collect_text_elements_recording_subtree_ends(
        node,
        depth,
        frame,
        resources,
        theme,
        cache,
        elements,
        &mut BTreeMap::new(),
    )
}

// cite: frameworks-base ViewGroup.java#dispatchDraw, buildOrderedChildList
pub(crate) fn collect_text_elements_recording_subtree_ends(
    node: &ViewNode,
    depth: usize,
    frame: LayoutFrame,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    elements: &mut Vec<LayoutTextElement>,
    subtree_ends: &mut BTreeMap<u32, usize>,
) -> Result<()> {
    if !is_node_visible(node) {
        return Ok(());
    }

    // cite: frameworks-base View.java#setOnClickListener, performClick
    let mut needs_click_target = attribute(node, CLICK_LISTENER_ATTR).is_some();
    if let Some(content) = node_render_content_cached(node, resources, theme, cache)? {
        let kind = text_element_kind(node);
        needs_click_target &= kind == LayoutTextKind::Label
            && content.background_color.is_some()
            && content.text.is_empty()
            && content.drawable_resource_id.is_none();
        elements.push(LayoutTextElement {
            text: content.text,
            kind,
            view_id: node_id(node).filter(|_| !needs_click_target),
            on_click: node_on_click(node),
            drawable_resource_id: content.drawable_resource_id,
            drawable_padding: content.drawable_padding,
            drawable_tint: content.drawable_tint,
            drawable_center_inside: content.drawable_center_inside,
            drawable: None,
            text_size: content.text_size,
            text_padding_left: content.text_padding_left,
            text_padding_right: content.text_padding_right,
            text_color: content.text_color,
            background_color: content.background_color,
            background_corner_radius: content.background_corner_radius,
            background_border_color: content.background_border_color,
            background_border_width: content.background_border_width,
            elevation_px: content.elevation_px,
            alignment: node_text_alignment(node),
            accessory: node_accessory(node),
            editable: is_edit_text_node(node),
            enabled: node_enabled(node),
            depth,
            frame: Some(frame),
            clip: None,
            parent_clip: None,
        });
    }
    if let Some(view_id) = node_id(node).filter(|_| needs_click_target) {
        elements.push(LayoutTextElement {
            enabled: node_enabled(node),
            ..empty_click_target(view_id, frame)
        });
    }

    // cite: frameworks-base ScrollView.java#measureChild
    if node.name.ends_with("ScrollView") && !node.name.ends_with("HorizontalScrollView") {
        let content_frame = LayoutFrame {
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height.max(4096),
        };
        let mut scroll_elements = Vec::new();
        let mut scroll_subtree_ends = BTreeMap::new();
        for (child, child_frame) in measure_child_frames(node, content_frame) {
            collect_text_elements_recording_subtree_ends(
                child,
                depth + 1,
                child_frame,
                resources,
                theme,
                cache,
                &mut scroll_elements,
                &mut scroll_subtree_ends,
            )?;
        }
        for element in &mut scroll_elements {
            if element.clip.is_none() {
                element.clip = Some(frame);
            }
        }
        let scroll_start = elements.len();
        for (view_id, end) in scroll_subtree_ends {
            subtree_ends.insert(view_id, scroll_start + end);
        }
        elements.extend(scroll_elements);
        record_subtree_end(node, elements, subtree_ends);
        return Ok(());
    }

    let first_child_element = elements.len();
    for (child, child_frame) in measure_child_frames(node, frame) {
        collect_text_elements_recording_subtree_ends(
            child,
            depth + 1,
            child_frame,
            resources,
            theme,
            cache,
            elements,
            subtree_ends,
        )?;
    }
    if is_placed_by_app(node) {
        clip_to_parent(&mut elements[first_child_element..], frame);
    }
    record_subtree_end(node, elements, subtree_ends);

    Ok(())
}

// cite: frameworks-base ViewGroup.java#FLAG_CLIP_CHILDREN, drawChild
pub(crate) fn clip_to_parent(elements: &mut [LayoutTextElement], parent: LayoutFrame) {
    for element in elements {
        element.parent_clip = Some(
            element
                .parent_clip
                .map_or(parent, |clip| clip.intersect(parent)),
        );
    }
}

fn record_subtree_end(
    node: &ViewNode,
    elements: &[LayoutTextElement],
    subtree_ends: &mut BTreeMap<u32, usize>,
) {
    if let Some(view_id) = node_id(node) {
        subtree_ends.insert(view_id, elements.len());
    }
}

pub(crate) type AdapterRowLayout = (u32, BTreeMap<u32, u32>);

pub(crate) struct AdapterRowsRender {
    pub(crate) item_tree: ViewNode,
    pub(crate) item_trees: BTreeMap<AdapterRowLayout, ViewNode>,
    pub(crate) rows: Vec<AdapterRowRender>,
    pub(crate) image_intrinsic_sizes: BTreeMap<u32, (u32, u32)>,
}

pub(crate) struct AdapterRowRender {
    pub(crate) click_id: u32,
    pub(crate) place: Option<[i32; 4]>,
    pub(crate) click_targets: BTreeMap<u32, u32>,
    pub(crate) layout: Option<AdapterRowLayout>,
    pub(crate) background_color: Option<u32>,
    pub(crate) texts: BTreeMap<u32, String>,
    pub(crate) images: BTreeMap<u32, u32>,
    pub(crate) enabled_states: BTreeMap<u32, bool>,
    pub(crate) checked_states: BTreeMap<u32, bool>,
    pub(crate) visibilities: BTreeMap<u32, i32>,
}

pub(crate) fn collect_adapter_view_frames(
    node: &ViewNode,
    frame: LayoutFrame,
    adapter_ids: &BTreeSet<u32>,
    frames: &mut BTreeMap<u32, LayoutFrame>,
) {
    let mut clips = ViewFrameClips::default();
    collect_adapter_view_frames_with_clip(
        node,
        frame,
        ViewFrameClip::default(),
        adapter_ids,
        frames,
        &mut clips,
    );
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ViewFrameClip {
    pub(crate) scroll: Option<LayoutFrame>,
    pub(crate) parent: Option<LayoutFrame>,
}

pub(crate) type ViewFrameClips = BTreeMap<u32, ViewFrameClip>;

// cite: frameworks-base AbsListView.java#mStackFromBottom
pub(crate) fn stacks_from_bottom(node: &ViewNode, view_id: u32) -> bool {
    (node_id(node) == Some(view_id) && bool_attribute(node, "stackFromBottom"))
        || node
            .children
            .iter()
            .any(|child| stacks_from_bottom(child, view_id))
}

// cite: frameworks-base ScrollView.java#measureChild
pub(crate) fn collect_adapter_view_frames_with_clip(
    node: &ViewNode,
    frame: LayoutFrame,
    clip: ViewFrameClip,
    adapter_ids: &BTreeSet<u32>,
    frames: &mut BTreeMap<u32, LayoutFrame>,
    clips: &mut ViewFrameClips,
) {
    if !is_node_visible(node) {
        return;
    }

    if let Some(id) = node_id(node) {
        if adapter_ids.contains(&id) {
            frames.insert(id, frame);
            clips.insert(id, clip);
        }
    }

    let (measure_frame, scroll) =
        if node.name.ends_with("ScrollView") && !node.name.ends_with("HorizontalScrollView") {
            (
                LayoutFrame {
                    x: frame.x,
                    y: frame.y,
                    width: frame.width,
                    height: frame.height.max(4096),
                },
                Some(clip.scroll.unwrap_or(frame)),
            )
        } else {
            (frame, clip.scroll)
        };
    let parent = if is_placed_by_app(node) {
        Some(clip.parent.map_or(frame, |outer| outer.intersect(frame)))
    } else {
        clip.parent
    };
    let child_clip = ViewFrameClip { scroll, parent };

    for (child, child_frame) in measure_child_frames(node, measure_frame) {
        collect_adapter_view_frames_with_clip(
            child,
            child_frame,
            child_clip,
            adapter_ids,
            frames,
            clips,
        );
    }
}

#[cfg(test)]
pub(crate) fn collect_adapter_rows_elements(
    adapter: &AdapterRowsRender,
    list_frame: LayoutFrame,
    window_height: u32,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    elements: &mut Vec<LayoutTextElement>,
) -> Result<()> {
    let mut cache = LayoutResolutionCache::default();
    collect_adapter_rows_elements_cached(
        adapter,
        list_frame,
        false,
        window_height,
        resources,
        theme,
        &mut cache,
        elements,
    )
}

// cite: frameworks-base ListView.java#measureHeightOfChildren
pub(crate) fn adapter_rows_height(
    adapter: &AdapterRowsRender,
    container: &ViewNode,
    list_width: u32,
) -> u32 {
    let places = adapter.rows.iter().filter_map(|row| row.place);
    // cite: androidx RecyclerView.java#onMeasure, onLayout
    match places.map(|[_, _, _, bottom]| bottom).max() {
        Some(bottom) => bottom.max(0).unsigned_abs(),
        None => vertical_wrap_content_height(container, i32::MAX as u32, list_width),
    }
}

// cite: frameworks-base ListView.java#measureHeightOfChildren
pub(crate) fn apply_adapter_rows_height(node: &mut ViewNode, view_id: u32, height: u32) {
    if node_id(node) == Some(view_id) {
        set_node_attribute(
            node,
            ADAPTER_ROWS_HEIGHT_ATTR,
            height.to_string(),
            XmlValue::Integer(height as i32),
            None,
        );
    }
    for child in &mut node.children {
        apply_adapter_rows_height(child, view_id, height);
    }
}

pub(crate) fn adapter_rows_container(
    adapter: &AdapterRowsRender,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &LayoutResolutionCache,
) -> Result<ViewNode> {
    let config = theme.map(|theme| theme.config).unwrap_or_default();
    let mut row_nodes = Vec::with_capacity(adapter.rows.len());
    for row in &adapter.rows {
        let mut tree = row
            .layout
            .as_ref()
            .and_then(|layout| adapter.item_trees.get(layout))
            .unwrap_or(&adapter.item_tree)
            .clone();
        if let Some(color) = row.background_color {
            set_node_attribute(
                &mut tree,
                "background",
                format!("#{color:08x}"),
                XmlValue::Color(color),
                None,
            );
        }
        apply_adapter_row_overrides(&mut tree, row);
        let clickable_ids = row.click_targets.keys().copied().collect();
        mark_views(&mut tree, &clickable_ids, CLICK_LISTENER_ATTR);
        apply_runtime_visibility(&mut tree, &row.visibilities);
        apply_runtime_enabled(&mut tree, &row.enabled_states);
        apply_runtime_checked(&mut tree, &row.checked_states);
        apply_row_image_intrinsic_sizes(
            &mut tree,
            &adapter.image_intrinsic_sizes,
            resources,
            cache.table.as_deref(),
            config,
        )?;
        row_nodes.push(tree);
    }

    Ok(ViewNode {
        name: "LinearLayout".to_owned(),
        attributes: vec![ViewAttribute {
            name: "orientation".to_owned(),
            value: "1".to_owned(),
            typed_value: XmlValue::Integer(1),
            reference: None,
        }],
        children: row_nodes,
    })
}

pub(crate) fn collect_adapter_rows_elements_cached(
    adapter: &AdapterRowsRender,
    list_frame: LayoutFrame,
    stack_from_bottom: bool,
    window_height: u32,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    elements: &mut Vec<LayoutTextElement>,
) -> Result<()> {
    if adapter.rows.is_empty() {
        return Ok(());
    }

    let container = adapter_rows_container(adapter, resources, theme, cache)?;

    const ROW_HEIGHT_ESTIMATE: u32 = 160;
    let materialised_height = (adapter.rows.len() as u32).saturating_mul(ROW_HEIGHT_ESTIMATE);
    let window_bottom = i32::try_from(window_height).unwrap_or(i32::MAX);
    let container_frame = LayoutFrame {
        x: list_frame.x,
        y: list_frame.y,
        width: list_frame.width,
        height: length_between(list_frame.y, window_bottom).max(materialised_height),
    };

    let mut row_frames = measure_child_frames(&container, container_frame);
    for (row, (_, frame)) in adapter.rows.iter().zip(&mut row_frames) {
        if let Some([left, top, right, bottom]) = row.place {
            *frame = LayoutFrame {
                x: list_frame.x.saturating_add(left),
                y: list_frame.y.saturating_add(top),
                width: length_between(left, right),
                height: length_between(top, bottom),
            };
        }
    }
    // cite: frameworks-base ListView.java#fillUp, adjustViewsUpOrDown
    let shift = if stack_from_bottom {
        let rows_bottom = row_frames
            .iter()
            .map(|(_, frame)| frame.bottom())
            .max()
            .unwrap_or(list_frame.y);
        list_frame.bottom().saturating_sub(rows_bottom)
    } else {
        0
    };
    // cite: frameworks-base AbsListView.java#dispatchDraw, CLIP_TO_PADDING_MASK
    let viewport = LayoutFrame {
        height: length_between(list_frame.y, list_frame.bottom().min(window_bottom)),
        ..list_frame
    };

    for (row, (row_node, mut row_frame)) in adapter.rows.iter().zip(row_frames) {
        row_frame.y = row_frame.y.saturating_add(shift);
        if row_frame.y < list_frame.y && stack_from_bottom {
            continue;
        }
        let mut row_elements = vec![empty_click_target(row.click_id, row_frame)];
        collect_text_elements_cached(
            row_node,
            0,
            row_frame,
            resources,
            theme,
            cache,
            &mut row_elements,
        )?;
        for element in &mut row_elements[1..] {
            // cite: frameworks-base View.java#setOnClickListener, performClick
            element.view_id = element
                .view_id
                .and_then(|id| row.click_targets.get(&id).copied());
        }
        if row.place.is_some() {
            clip_to_parent(&mut row_elements, viewport);
        } else {
            for element in &mut row_elements {
                element.clip = Some(viewport);
            }
        }
        elements.extend(row_elements);
    }

    Ok(())
}

// cite: frameworks-base ViewGroup.java#addView
// cite: frameworks-base LinearLayout.java#VERTICAL
pub(crate) fn collect_dynamic_children_elements_cached(
    container: &crate::dex_run::DexDynamicViewGroup,
    container_node: Option<&ViewNode>,
    list_frame: LayoutFrame,
    scroll_clip: Option<LayoutFrame>,
    window_height: u32,
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    elements: &mut Vec<LayoutTextElement>,
) -> Result<()> {
    if container.children.is_empty() {
        return Ok(());
    }

    let in_flows = container_node
        .map(|node| measure_flow_children(container, node, list_frame))
        .unwrap_or_default();
    // cite: frameworks-base View.java#GONE, INVISIBLE
    let visible_rows: Vec<&crate::dex_run::DexDynamicView> = container
        .children
        .iter()
        .enumerate()
        .filter(|(index, row)| {
            row.visibility == ANDROID_VIEW_VISIBLE && !in_flows.contains_key(index)
        })
        .map(|(_, row)| row)
        .collect();

    let is_number_picker = container.container_tag_name == NUMBER_PICKER_TAG;
    let children = if is_number_picker {
        number_picker_rows(&visible_rows, resources, theme, cache)
    } else {
        visible_rows
            .iter()
            .map(|row| dynamic_view_to_view_node(row))
            .collect()
    };
    let wrapper = ViewNode {
        name: "LinearLayout".to_owned(),
        attributes: vec![ViewAttribute {
            name: "orientation".to_owned(),
            value: "1".to_owned(),
            typed_value: XmlValue::Integer(1),
            reference: None,
        }],
        children,
    };

    // cite: frameworks-base ScrollView.java#measureChild
    let content_frame = LayoutFrame {
        x: list_frame.x,
        y: list_frame.y,
        width: list_frame.width,
        height: window_height.max(4096),
    };

    let flowed: Vec<(ViewNode, LayoutFrame)> = in_flows
        .iter()
        .filter_map(|(index, frame)| {
            Some((
                dynamic_view_to_view_node(&container.children[*index]),
                (*frame)?,
            ))
        })
        .collect();
    let stacked = measure_child_frames(&wrapper, content_frame);
    let flowed = flowed.iter().map(|(node, frame)| (node, *frame));
    for (row_node, row_frame) in stacked.into_iter().chain(flowed) {
        let start = elements.len();
        collect_text_elements_cached(row_node, 0, row_frame, resources, theme, cache, elements)?;
        if let Some(clip) = scroll_clip {
            for element in &mut elements[start..] {
                if element.clip.is_none() {
                    element.clip = Some(clip);
                }
            }
        }
    }

    Ok(())
}

const NUMBER_PICKER_TAG: &str = "NumberPicker";
// cite: frameworks-base styles_material.xml#internalMaxHeight, internalMinWidth, selectionDividerHeight, selectionDividersDistance
const NUMBER_PICKER_HEIGHT: i32 = 180;
const NUMBER_PICKER_MIN_WIDTH: i32 = 64;
const NUMBER_PICKER_DIVIDER_HEIGHT: i32 = 2;
const NUMBER_PICKER_DIVIDERS_DISTANCE: i32 = 48;

// cite: frameworks-base NumberPicker.java#onMeasure, makeMeasureSpec
pub(crate) fn size_number_pickers(
    node: &mut ViewNode,
    containers: &BTreeMap<u32, &crate::dex_run::DexDynamicViewGroup>,
) {
    let is_number_picker = node_id(node)
        .and_then(|view_id| containers.get(&view_id))
        .is_some_and(|container| container.container_tag_name == NUMBER_PICKER_TAG);
    if is_number_picker {
        if signed_dimension_attribute(node, "layout_height") == Some(WRAP_CONTENT) {
            set_integer_attribute(node, "layout_height", NUMBER_PICKER_HEIGHT);
        }
        set_integer_attribute(node, "minWidth", NUMBER_PICKER_MIN_WIDTH);
    }

    for child in &mut node.children {
        size_number_pickers(child, containers);
    }
}

// cite: frameworks-base NumberPicker.java#onLayout, initializeSelectorWheel, onDraw
// cite: frameworks-base number_picker_material.xml#numberpicker_input
// cite: frameworks-base number_picker_divider_material.xml#colorControlNormal
// cite: frameworks-base themes_material.xml#colorControlNormal
fn number_picker_rows(
    views: &[&crate::dex_run::DexDynamicView],
    resources: Option<&[u8]>,
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
) -> Vec<ViewNode> {
    const ANDROID_ATTR_TEXT_COLOR_SECONDARY: u32 = 0x0101_0038;
    const BODY_TEXT_SIZE: i32 = 14;
    const GRAVITY_CENTER: i32 = 0x11;
    let wheel_row_height = NUMBER_PICKER_HEIGHT / 3;
    let above_dividers =
        (NUMBER_PICKER_HEIGHT - NUMBER_PICKER_DIVIDERS_DISTANCE) / 2 - NUMBER_PICKER_DIVIDER_HEIGHT;
    let divider_color = resources.and_then(|resources| {
        resolve_layout_theme_color_attribute_cached(
            resources,
            theme,
            cache,
            ANDROID_ATTR_TEXT_COLOR_SECONDARY,
        )
        .ok()
    });

    let mut rows = Vec::new();
    for (index, view) in views.iter().enumerate() {
        let is_input = view.tag_name == "EditText";
        let mut node = dynamic_view_to_view_node(view);
        set_integer_attribute(&mut node, "layout_width", MATCH_PARENT);
        set_integer_attribute(&mut node, "gravity", GRAVITY_CENTER);
        set_integer_attribute(&mut node, "textSize", BODY_TEXT_SIZE);
        if is_input {
            set_integer_attribute(&mut node, "layout_height", NUMBER_PICKER_DIVIDERS_DISTANCE);
        } else {
            set_integer_attribute(&mut node, "layout_height", wheel_row_height);
            let side = if index == 0 {
                "layout_marginBottom"
            } else {
                "layout_marginTop"
            };
            set_integer_attribute(&mut node, side, above_dividers - wheel_row_height);
        }

        let divider = || {
            let view = crate::dex_run::DexDynamicView {
                tag_name: "View".to_owned(),
                text: None,
                background_color: divider_color,
                drawable_resource_id: None,
                visibility: ANDROID_VIEW_VISIBLE,
                explicit_width: None,
                explicit_height: Some(NUMBER_PICKER_DIVIDER_HEIGHT as u32),
                click_id: None,
                children: Vec::new(),
            };
            let mut divider = dynamic_view_to_view_node(&view);
            set_integer_attribute(&mut divider, "layout_width", MATCH_PARENT);
            divider
        };
        if is_input {
            rows.extend([divider(), node, divider()]);
        } else {
            rows.push(node);
        }
    }
    rows
}

pub(crate) fn set_integer_attribute(node: &mut ViewNode, name: &str, value: i32) {
    set_node_attribute(
        node,
        name,
        value.to_string(),
        XmlValue::Integer(value),
        None,
    );
}

pub(crate) fn dynamic_view_to_view_node(view: &crate::dex_run::DexDynamicView) -> ViewNode {
    // cite: frameworks-base LinearLayout.java#generateDefaultLayoutParams
    let width_dimension = view
        .explicit_width
        .map(|width| width as i32)
        .unwrap_or(WRAP_CONTENT);
    let height_dimension = view
        .explicit_height
        .map(|height| height as i32)
        .unwrap_or(WRAP_CONTENT);
    let mut attributes = vec![
        ViewAttribute {
            name: "layout_width".to_owned(),
            value: width_dimension.to_string(),
            typed_value: XmlValue::Integer(width_dimension),
            reference: None,
        },
        ViewAttribute {
            name: "layout_height".to_owned(),
            value: height_dimension.to_string(),
            typed_value: XmlValue::Integer(height_dimension),
            reference: None,
        },
    ];

    if let Some(text) = &view.text {
        attributes.push(ViewAttribute {
            name: "text".to_owned(),
            value: text.clone(),
            typed_value: XmlValue::String(text.clone()),
            reference: None,
        });
    }
    if let Some(color) = view.background_color {
        attributes.push(ViewAttribute {
            name: "background".to_owned(),
            value: color.to_string(),
            typed_value: XmlValue::Color(color),
            reference: None,
        });
    }
    if let Some(resource_id) = view.drawable_resource_id {
        attributes.push(ViewAttribute {
            name: "src".to_owned(),
            value: String::new(),
            typed_value: XmlValue::Reference(resource_id),
            reference: Some(resource_id),
        });
    }

    let mut node = ViewNode {
        name: view.tag_name.clone(),
        attributes,
        children: view
            .children
            .iter()
            .map(dynamic_view_to_view_node)
            .collect(),
    };
    set_node_visibility(&mut node, view.visibility);
    // cite: frameworks-base View.java#setOnClickListener, setOnLongClickListener
    if let Some(click_id) = view.click_id {
        let id = XmlValue::Reference(click_id as u32);
        set_node_attribute(
            &mut node,
            "id",
            click_id.to_string(),
            id,
            Some(click_id as u32),
        );
        let mark = XmlValue::Boolean(true);
        set_node_attribute(
            &mut node,
            CLICK_LISTENER_ATTR,
            "true".to_owned(),
            mark,
            None,
        );
    }

    node
}

fn empty_click_target(click_id: u32, frame: LayoutFrame) -> LayoutTextElement {
    LayoutTextElement {
        text: String::new(),
        kind: LayoutTextKind::Label,
        view_id: Some(click_id),
        on_click: None,
        drawable_resource_id: None,
        drawable_padding: 0,
        drawable_tint: None,
        drawable_center_inside: false,
        drawable: None,
        text_size: None,
        text_padding_left: 0,
        text_padding_right: 0,
        text_color: None,
        background_color: None,
        background_corner_radius: 0,
        background_border_color: None,
        background_border_width: 0,
        elevation_px: 0,
        alignment: LayoutTextAlignment::Start,
        accessory: None,
        editable: false,
        enabled: true,
        depth: 0,
        frame: Some(frame),
        parent_clip: None,
        clip: None,
    }
}

fn apply_row_image_intrinsic_sizes(
    node: &mut ViewNode,
    sizes: &BTreeMap<u32, (u32, u32)>,
    resources: Option<&[u8]>,
    table: Option<&resource_table::ResourceTable>,
    config: resource_table::ResourceResolutionConfig,
) -> Result<()> {
    if (node.name.ends_with("ImageView") || is_image_button_node(node))
        && node_intrinsic_image_size(node).is_none()
    {
        if let Some(resource_id) =
            image_drawable_resource_id_with_table(node, resources, table, config)?
        {
            if let Some(&(width, height)) = sizes.get(&resource_id) {
                set_node_attribute(
                    node,
                    INTRINSIC_IMAGE_WIDTH_ATTR,
                    width.to_string(),
                    XmlValue::Integer(width as i32),
                    None,
                );
                set_node_attribute(
                    node,
                    INTRINSIC_IMAGE_HEIGHT_ATTR,
                    height.to_string(),
                    XmlValue::Integer(height as i32),
                    None,
                );
            }
        }
    }

    for child in &mut node.children {
        apply_row_image_intrinsic_sizes(child, sizes, resources, table, config)?;
    }

    Ok(())
}

fn apply_adapter_row_overrides(node: &mut ViewNode, row: &AdapterRowRender) {
    if let Some(id) = node_id(node) {
        if let Some(text) = row.texts.get(&id) {
            set_node_attribute(
                node,
                "text",
                text.clone(),
                XmlValue::String(text.clone()),
                None,
            );
        }
        if let Some(drawable_resource_id) = row.images.get(&id) {
            set_node_attribute(
                node,
                "src",
                String::new(),
                XmlValue::Reference(*drawable_resource_id),
                Some(*drawable_resource_id),
            );
        }
    }

    for child in &mut node.children {
        apply_adapter_row_overrides(child, row);
    }
}

fn set_node_attribute(
    node: &mut ViewNode,
    name: &str,
    value: String,
    typed_value: XmlValue,
    reference: Option<u32>,
) {
    if let Some(attribute) = node
        .attributes
        .iter_mut()
        .find(|attribute| attribute.name == name)
    {
        attribute.value = value;
        attribute.typed_value = typed_value;
        attribute.reference = reference;
        return;
    }

    node.attributes.push(ViewAttribute {
        name: name.to_owned(),
        value,
        typed_value,
        reference,
    });
}

pub(crate) fn collect_view_visibilities(node: &ViewNode, visibilities: &mut BTreeMap<u32, i32>) {
    if let (Some(view_id), Some(visibility)) = (node_id(node), node_visibility(node)) {
        visibilities.insert(view_id, visibility);
    }

    for child in &node.children {
        collect_view_visibilities(child, visibilities);
    }
}

pub(crate) fn apply_runtime_visibility(node: &mut ViewNode, visibilities: &BTreeMap<u32, i32>) {
    if let Some(view_id) = node_id(node) {
        if let Some(visibility) = visibilities.get(&view_id) {
            set_node_visibility(node, *visibility);
        }
    }

    for child in &mut node.children {
        apply_runtime_visibility(child, visibilities);
    }
}

pub(crate) fn place_app_children(
    node: &mut ViewNode,
    places_by_parent: &BTreeMap<u32, BTreeMap<u32, [i32; 4]>>,
) {
    if let Some(places) = node_id(node).and_then(|view_id| places_by_parent.get(&view_id)) {
        set_integer_attribute(node, PLACED_BY_APP_ATTR, 1);
        for child in &mut node.children {
            let Some(bounds) = node_id(child).and_then(|view_id| places.get(&view_id)) else {
                continue;
            };
            for (name, edge) in APP_BOUNDS_ATTRS.into_iter().zip(*bounds) {
                set_integer_attribute(child, name, edge);
            }
        }
    }

    for child in &mut node.children {
        place_app_children(child, places_by_parent);
    }
}

pub(crate) fn mark_views(node: &mut ViewNode, view_ids: &BTreeSet<u32>, mark: &str) {
    if node_id(node).is_some_and(|view_id| view_ids.contains(&view_id)) {
        set_node_attribute(node, mark, "true".to_owned(), XmlValue::Boolean(true), None);
    }

    for child in &mut node.children {
        mark_views(child, view_ids, mark);
    }
}

// cite: frameworks-base View.java#setEnabled, isEnabled
// cite: frameworks-base TextView.java#TextView
pub(crate) fn node_enabled(node: &ViewNode) -> bool {
    let attribute = node
        .attributes
        .iter()
        .find(|attribute| attribute.name == "__runtime_enabled")
        .or_else(|| {
            super::content::is_text_view_node(node)
                .then(|| attribute(node, "enabled"))
                .flatten()
        });
    let Some(attribute) = attribute else {
        return true;
    };
    match attribute.typed_value {
        XmlValue::Boolean(value) => value,
        XmlValue::Integer(value) => value != 0,
        _ => attribute.value != "false" && attribute.value != "0",
    }
}

pub(crate) fn set_node_enabled(node: &mut ViewNode, enabled: bool) {
    set_node_attribute(
        node,
        "__runtime_enabled",
        if enabled { "true" } else { "false" }.to_owned(),
        XmlValue::Boolean(enabled),
        None,
    );
}

pub(crate) fn apply_runtime_enabled(node: &mut ViewNode, enabled_states: &BTreeMap<u32, bool>) {
    if let Some(view_id) = node_id(node) {
        if let Some(enabled) = enabled_states.get(&view_id) {
            set_node_enabled(node, *enabled);
        }
    }

    for child in &mut node.children {
        apply_runtime_enabled(child, enabled_states);
    }
}

// cite: frameworks-base CompoundButton.java#setChecked, isChecked
// cite: frameworks-base CheckedTextView.java#setChecked, isChecked
pub(crate) fn apply_runtime_checked(node: &mut ViewNode, checked_states: &BTreeMap<u32, bool>) {
    if let Some(checked) = node_id(node).and_then(|view_id| checked_states.get(&view_id)) {
        set_node_attribute(
            node,
            "checked",
            checked.to_string(),
            XmlValue::Boolean(*checked),
            None,
        );
    }

    for child in &mut node.children {
        apply_runtime_checked(child, checked_states);
    }
}

// cite: frameworks-base AttributeResolution.cpp#GetXmlStyleBag
pub(crate) fn node_style_resource_id(
    node: &ViewNode,
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
) -> Option<u32> {
    let Some(style_attr) = attribute(node, "style") else {
        let default_style_attribute = widget_default_style_attribute(&node.name)?;
        return theme_style_reference(resources, theme?, cache, default_style_attribute);
    };
    match style_attr.typed_value {
        XmlValue::Reference(id) if id != 0 => Some(id),
        XmlValue::AttributeReference(attribute_id) => {
            theme_style_reference(resources, theme?, cache, attribute_id)
        }
        _ => None,
    }
}

fn theme_style_reference(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    attribute_id: u32,
) -> Option<u32> {
    let primitive = resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)?;
    match primitive {
        resource_table::ResourcePrimitive::Reference(id) if id != 0 => Some(id),
        _ => None,
    }
}

// cite: frameworks-base Button.java#getButtonDefaultStyleAttr
// cite: frameworks-base EditText.java#EditText
// cite: frameworks-base public-final.xml#buttonStyle, editTextStyle
fn widget_default_style_attribute(node_name: &str) -> Option<u32> {
    match node_name {
        "Button" | "android.widget.Button" => Some(0x0101_0048),
        "EditText" | "android.widget.EditText" => Some(0x0101_006e),
        _ => None,
    }
}

fn style_attribute_shadowed_by_inline(node: &ViewNode, name: &str) -> bool {
    if attribute(node, name).is_some() {
        return true;
    }
    match name {
        "paddingHorizontal" | "paddingVertical" => attribute(node, "padding").is_some(),
        "paddingLeft" | "paddingRight" | "paddingStart" | "paddingEnd" => {
            attribute(node, "padding").is_some() || attribute(node, "paddingHorizontal").is_some()
        }
        "paddingTop" | "paddingBottom" => {
            attribute(node, "padding").is_some() || attribute(node, "paddingVertical").is_some()
        }
        "layout_marginLeft"
        | "layout_marginRight"
        | "layout_marginStart"
        | "layout_marginEnd"
        | "layout_marginTop"
        | "layout_marginBottom" => attribute(node, "layout_margin").is_some(),
        _ => false,
    }
}

// cite: frameworks-base AttributeResolution.cpp#GetXmlStyleBag, ApplyStyle
// cite: frameworks-base LayoutInflater.java#createViewFromTag
pub(crate) fn apply_style_attributes(
    node: &mut ViewNode,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
) {
    let mut overlaid;
    let theme = match attribute(node, "theme").map(|attribute| &attribute.typed_value) {
        Some(&XmlValue::Reference(resource_id)) if resource_id != 0 => {
            overlaid = theme.clone();
            overlaid.styles.push(LayoutThemeStyle {
                resource_id,
                force: true,
            });
            &overlaid
        }
        _ => theme,
    };

    let mut entries = BTreeMap::new();
    if let Some(style_resource_id) = node_style_resource_id(node, resources, Some(theme), cache) {
        collect_style_bag_entries(
            resources,
            theme,
            cache,
            style_resource_id,
            &mut BTreeSet::new(),
            &mut entries,
        );
    }
    for (name, primitive) in &entries {
        if matches!(
            name.as_str(),
            "id" | "style" | "text" | "background" | "backgroundTint" | "textColor"
        ) || style_attribute_shadowed_by_inline(node, name)
        {
            continue;
        }
        push_style_attribute(node, name, primitive);
    }
    // cite: frameworks-base TextView.java#readTextAppearance
    // cite: frameworks-base attrs.xml#TextAppearance
    let mut appearance_entries = BTreeMap::new();
    if let Some(appearance_id) =
        attribute(node, "textAppearance").and_then(|attribute| match attribute.typed_value {
            XmlValue::Reference(id) if id != 0 => Some(id),
            XmlValue::AttributeReference(id) => theme_style_reference(resources, theme, cache, id),
            _ => None,
        })
    {
        collect_style_bag_entries(
            resources,
            theme,
            cache,
            appearance_id,
            &mut BTreeSet::new(),
            &mut appearance_entries,
        );
    }
    for name in ["textSize", "textColor"] {
        if entries.contains_key(name) || attribute(node, name).is_some() {
            continue;
        }
        if let Some(primitive) = appearance_entries.get(name) {
            push_style_attribute(node, name, primitive);
        }
    }
    if attribute(node, "textSize").is_none() {
        let framework_size = attribute(node, "textAppearance")
            .and_then(|attribute| match attribute.typed_value {
                XmlValue::AttributeReference(id) => Some(id),
                _ => None,
            })
            .and_then(crate::android_framework::framework_text_appearance_size_px);
        if let Some(size) = framework_size {
            set_node_attribute(
                node,
                "textSize",
                size.to_string(),
                XmlValue::Integer(size),
                None,
            );
        }
    }
    // cite: frameworks-base public-final.xml#background, textColor, textSize, padding
    for (name, attribute_id) in [
        ("background", 0x0101_00d4),
        ("textColor", 0x0101_0098),
        ("textSize", 0x0101_0095),
        ("padding", 0x0101_00d5),
    ] {
        if entries.contains_key(name) || style_attribute_shadowed_by_inline(node, name) {
            continue;
        }
        if let Some(primitive) =
            resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)
        {
            push_style_attribute(node, name, &primitive);
        }
    }

    for child in &mut node.children {
        apply_style_attributes(child, resources, theme, cache);
    }
}

fn push_style_attribute(
    node: &mut ViewNode,
    name: &str,
    primitive: &resource_table::ResourcePrimitive,
) {
    if let Some((value, typed_value, reference)) = style_primitive_to_view_attribute(primitive) {
        node.attributes.push(ViewAttribute {
            name: name.to_owned(),
            value,
            typed_value,
            reference,
        });
    }
}

fn collect_style_bag_entries(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    style_resource_id: u32,
    visited: &mut BTreeSet<u32>,
    entries: &mut BTreeMap<String, resource_table::ResourcePrimitive>,
) {
    if !visited.insert(style_resource_id) {
        return;
    }
    let Some(resource) =
        resolve_layout_resource_value_cached(resources, Some(theme), cache, style_resource_id)
            .ok()
            .flatten()
    else {
        return;
    };
    let resource_table::ResourcePrimitive::Bag(bag) = resource.value else {
        return;
    };
    if let Some(parent) = bag.parent {
        collect_style_bag_entries(resources, theme, cache, parent, visited, entries);
    }
    for entry in bag.entries {
        let Some(name) = resolve_style_attribute_name(resources, theme, cache, entry.name) else {
            continue;
        };
        entries.insert(name, entry.value);
    }
}

fn resolve_style_attribute_name(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    attribute_id: u32,
) -> Option<String> {
    if let Some(name) = crate::android_framework::framework_layout_attribute_name(attribute_id) {
        return Some(name.to_owned());
    }
    if crate::android_framework::is_framework_package_resource_id(attribute_id) {
        return None;
    }
    resolve_layout_resource_value_cached(resources, Some(theme), cache, attribute_id)
        .ok()
        .flatten()
        .map(|resource| resource.key_name)
}

fn style_primitive_to_view_attribute(
    primitive: &resource_table::ResourcePrimitive,
) -> Option<(String, XmlValue, Option<u32>)> {
    match primitive {
        resource_table::ResourcePrimitive::Reference(0) => {
            Some((String::new(), XmlValue::Null, None))
        }
        resource_table::ResourcePrimitive::Reference(id) => {
            Some((format!("@0x{id:08x}"), XmlValue::Reference(*id), Some(*id)))
        }
        resource_table::ResourcePrimitive::Attribute(id) => Some((
            format!("?0x{id:08x}"),
            XmlValue::AttributeReference(*id),
            None,
        )),
        resource_table::ResourcePrimitive::Dimension(raw) => Some((
            format!("dimension:0x{raw:08x}"),
            XmlValue::Dimension(*raw),
            None,
        )),
        resource_table::ResourcePrimitive::Integer(v) => {
            Some((v.to_string(), XmlValue::Integer(*v), None))
        }
        resource_table::ResourcePrimitive::Hex(v) => {
            Some((format!("0x{v:08x}"), XmlValue::Hex(*v), None))
        }
        resource_table::ResourcePrimitive::Boolean(v) => {
            Some((v.to_string(), XmlValue::Boolean(*v), None))
        }
        resource_table::ResourcePrimitive::Color(v) => {
            Some((format!("#{v:08x}"), XmlValue::Color(*v), None))
        }
        resource_table::ResourcePrimitive::Float(bits) => Some((
            format!("float-bits:0x{bits:08x}"),
            XmlValue::Float(*bits),
            None,
        )),
        resource_table::ResourcePrimitive::String(s) => {
            Some((s.clone(), XmlValue::String(s.clone()), None))
        }
        _ => None,
    }
}

// cite: frameworks-base TypedArray.java#getDimensionPixelSize, peekValue
// cite: androidx themes_base.xml#actionBarSize
pub(crate) fn apply_theme_attribute_dimensions(
    node: &mut ViewNode,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
) {
    for attribute in &mut node.attributes {
        let pixels = match attribute.typed_value {
            XmlValue::AttributeReference(attribute_id) => {
                resolve_layout_theme_dimension_attribute_cached(
                    resources,
                    Some(theme),
                    cache,
                    attribute_id,
                )
            }
            XmlValue::Reference(resource_id) => {
                resolve_layout_dimension_resource_inner(resources, Some(theme), cache, resource_id)
            }
            _ => continue,
        };
        let Ok(pixels) = pixels else {
            continue;
        };

        attribute.value = pixels.to_string();
        attribute.typed_value = XmlValue::Integer(pixels);
        attribute.reference = None;
    }

    for child in &mut node.children {
        apply_theme_attribute_dimensions(child, resources, theme, cache);
    }
}

// cite: frameworks-base TextView.java#setText
pub(crate) fn apply_runtime_texts(node: &mut ViewNode, texts: &BTreeMap<u32, String>) {
    if let Some(view_id) = node_id(node) {
        if let Some(text) = texts.get(&view_id) {
            if !text.is_empty() || attribute_value(node, "text").is_some() {
                set_node_text(node, text);
            }
        }
    }

    for child in &mut node.children {
        apply_runtime_texts(child, texts);
    }
}

pub(crate) fn set_node_text(node: &mut ViewNode, text: &str) {
    if let Some(attribute) = node
        .attributes
        .iter_mut()
        .find(|attribute| attribute.name == "text")
    {
        attribute.value = text.to_owned();
        attribute.typed_value = XmlValue::String(text.to_owned());
        attribute.reference = None;
        return;
    }

    node.attributes.push(ViewAttribute {
        name: "text".to_owned(),
        value: text.to_owned(),
        typed_value: XmlValue::String(text.to_owned()),
        reference: None,
    });
}

pub(crate) fn set_node_visibility(node: &mut ViewNode, visibility: i32) {
    if let Some(attribute) = node
        .attributes
        .iter_mut()
        .find(|attribute| attribute.name == "visibility")
    {
        attribute.value = visibility.to_string();
        attribute.typed_value = XmlValue::Integer(visibility);
        attribute.reference = None;
        return;
    }

    node.attributes.push(ViewAttribute {
        name: "visibility".to_owned(),
        value: visibility.to_string(),
        typed_value: XmlValue::Integer(visibility),
        reference: None,
    });
}
