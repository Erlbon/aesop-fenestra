use super::*;
use crate::android_framework;
use crate::dex_run::DexDynamicViewGroup;
use crate::framework::android::content::res::impls::{measure_spec_is_exactly, measure_spec_size};
use crate::trace;

const MAX_THEME_ATTRIBUTE_REFERENCE_COUNT: usize = 20;
const MAX_RESOURCE_REFERENCE_COUNT: usize = 20;

pub fn load_drawable_resource(
    apk: &CachedApk,
    resource_id: u32,
    theme: &LayoutTheme,
) -> Result<LayoutDrawable> {
    let resources = apk.required_resources()?;
    load_drawable_resource_from_apk(apk, resources.bytes(), resource_id, theme)
}

pub fn summarize_activity_layouts(
    apk: &CachedApk,
    snapshot: &DexViewSnapshot,
    window_width: u32,
    window_height: u32,
) -> Result<LayoutRenderSummary> {
    let layout_ids = snapshot_layout_ids(snapshot);
    let theme = layout_theme_from_snapshot(snapshot);
    trace::count("perf", "layout render layout ids", layout_ids.len() as u64);

    if layout_ids.is_empty() {
        return Ok(LayoutRenderSummary {
            lines: vec!["layouts: none reached".to_owned()],
            text_elements: Vec::new(),
            view_visibilities: Vec::new(),
            scrollable_view_ids: BTreeSet::new(),
            placed_views: Vec::new(),
        });
    }

    let table = apk.required_resources()?;
    let resources = table.bytes();
    let mut lines = Vec::new();
    let mut text_elements = Vec::new();
    let mut visibility_by_id = BTreeMap::new();
    let mut scrollable_view_ids = BTreeSet::new();
    let ids_to_place: BTreeSet<u32> = snapshot
        .view_ids_to_place
        .iter()
        .filter_map(|view_id| u32::try_from(*view_id).ok())
        .collect();
    let mut placed_frames = BTreeMap::new();
    let surface_view_ids: BTreeSet<u32> = snapshot
        .surface_view_ids
        .iter()
        .filter_map(|view_id| u32::try_from(*view_id).ok())
        .collect();
    let click_listener_view_ids: BTreeSet<u32> = snapshot
        .click_listeners
        .iter()
        .filter_map(|listener| u32::try_from(listener.view_id).ok())
        .collect();
    let app_places_by_parent: BTreeMap<u32, BTreeMap<u32, [i32; 4]>> = snapshot
        .app_placed_children
        .iter()
        .filter_map(|(parent_id, children)| {
            let children = children
                .iter()
                .filter_map(|(view_id, bounds)| Some((u32::try_from(*view_id).ok()?, *bounds)))
                .collect();
            Some((u32::try_from(*parent_id).ok()?, children))
        })
        .collect();
    let runtime_visibility_by_id = runtime_visibility_by_id(snapshot);
    // cite: frameworks-base View.java#isVisibleToUser
    let transparent_by_id: BTreeMap<u32, i32> = snapshot
        .transparent_view_ids
        .iter()
        .filter_map(|view_id| Some((u32::try_from(*view_id).ok()?, ANDROID_VIEW_INVISIBLE)))
        .collect();
    let runtime_enabled_by_id = runtime_enabled_by_id(&snapshot.view_enabled_states);
    let runtime_checked_by_id = runtime_checked_by_id(&snapshot.view_checked_states);
    let runtime_texts_by_id = runtime_texts_by_id(snapshot);

    let adapter_render = load_adapter_rows_render(apk, &table, &theme, snapshot)?;
    let adapter_ids: BTreeSet<u32> = adapter_render.keys().copied().collect();
    let adapter_item_layout_ids: BTreeSet<u32> = snapshot
        .adapter_rows
        .iter()
        .flat_map(|adapter| {
            positive_resource_id(adapter.item_layout_id)
                .into_iter()
                .chain(
                    adapter
                        .rows
                        .iter()
                        .filter_map(|row| row.layout_id.and_then(positive_resource_id)),
                )
        })
        .collect();
    let dynamic_children_by_id: BTreeMap<u32, &DexDynamicViewGroup> = snapshot
        .dynamic_children
        .iter()
        .map(|container| (container.container_view_id, container))
        .collect();
    let dynamic_children_ids: BTreeSet<u32> = dynamic_children_by_id.keys().copied().collect();
    let content_layout_ids: BTreeSet<u32> = snapshot
        .content_layouts
        .iter()
        .filter_map(|value| positive_resource_id(*value))
        .collect();
    let container_layouts_by_id: BTreeMap<u32, u32> = snapshot
        .container_layouts
        .iter()
        .filter_map(|(container_id, layout_id)| {
            positive_resource_id(*layout_id)
                .filter(|id| !content_layout_ids.contains(id))
                .map(|id| (*container_id, id))
        })
        .collect();
    let spliced_layout_ids: BTreeSet<u32> = container_layouts_by_id.values().copied().collect();

    let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(&table));

    for layout_id in layout_ids {
        if adapter_item_layout_ids.contains(&layout_id) || spliced_layout_ids.contains(&layout_id) {
            continue;
        }
        let resource = {
            let _span = trace::stat_span("perf", "layout resolve layout resource");
            resolve_layout_resource_from_table(&table, layout_id, theme.config)?
        };
        let events = {
            let _span = trace::stat_span("perf", "layout read and parse XML events");
            read_layout_events(apk, &resource)?
        };
        let mut tree = {
            let _span = trace::stat_span("perf", "layout load view tree");
            load_layout_tree_with_events(
                apk,
                resources,
                &resource,
                &events,
                &theme,
                0,
                &mut BTreeSet::new(),
            )?
        };
        if !container_layouts_by_id.is_empty() {
            splice_container_layouts(
                &mut tree,
                apk,
                &table,
                resources,
                &theme,
                &container_layouts_by_id,
                0,
            )?;
        }
        mark_views(&mut tree, &surface_view_ids, SURFACE_VIEW_ATTR);
        mark_views(&mut tree, &click_listener_view_ids, CLICK_LISTENER_ATTR);
        place_app_children(&mut tree, &app_places_by_parent);
        size_number_pickers(&mut tree, &dynamic_children_by_id);
        apply_runtime_visibility(&mut tree, &runtime_visibility_by_id);
        apply_runtime_enabled(&mut tree, &runtime_enabled_by_id);
        apply_runtime_checked(&mut tree, &runtime_checked_by_id);
        apply_runtime_texts(&mut tree, &runtime_texts_by_id);
        apply_style_attributes(&mut tree, resources, &theme, &mut cache);
        apply_theme_attribute_dimensions(&mut tree, resources, &theme, &mut cache);
        populate_tree_color_state_lists(apk, resources, &theme, &mut cache, &tree);
        share_table_column_widths(&mut tree, window_width);
        let window_frame = LayoutFrame {
            x: 0,
            y: 0,
            width: window_width,
            height: window_height,
        };
        if !adapter_ids.is_empty() {
            let mut list_frames = BTreeMap::new();
            collect_adapter_view_frames(&tree, window_frame, &adapter_ids, &mut list_frames);
            for (view_id, frame) in list_frames {
                let adapter = &adapter_render[&view_id];
                let rows = adapter_rows_container(adapter, Some(resources), Some(&theme), &cache)?;
                let height = adapter_rows_height(adapter, &rows, frame.width);
                apply_adapter_rows_height(&mut tree, view_id, height);
            }
        }
        // cite: frameworks-base ViewRootImpl.java#getRootMeasureSpec
        let window_frame = if snapshot.window_wraps_content {
            LayoutFrame {
                height: at_most_height(&tree, window_height, window_width).min(window_height),
                ..window_frame
            }
        } else {
            window_frame
        };

        lines.push(format_layout_summary(&resource, &events));
        lines.extend(render_view_tree_lines(
            &tree,
            MAX_RENDERED_TREE_LINES_PER_LAYOUT,
        ));
        if !ids_to_place.is_empty() {
            collect_adapter_view_frames(&tree, window_frame, &ids_to_place, &mut placed_frames);
        }
        let mut layout_text_elements = Vec::new();
        let mut subtree_ends = BTreeMap::new();
        collect_view_visibilities(&tree, &mut visibility_by_id);
        apply_runtime_visibility(&mut tree, &transparent_by_id);
        collect_scrollable_view_ids(&tree, false, &mut scrollable_view_ids);
        {
            let _span = trace::stat_span("perf", "layout collect text elements");
            collect_text_elements_recording_subtree_ends(
                &tree,
                0,
                window_frame,
                Some(resources),
                Some(&theme),
                &mut cache,
                &mut layout_text_elements,
                &mut subtree_ends,
            )?;
        }
        let mut insertions = Vec::new();
        if !adapter_render.is_empty() {
            let _span = trace::stat_span("perf", "layout expand adapter rows");
            let mut adapter_frames = BTreeMap::new();
            let mut adapter_clips = ViewFrameClips::new();
            collect_adapter_view_frames_with_clip(
                &tree,
                window_frame,
                ViewFrameClip::default(),
                &adapter_ids,
                &mut adapter_frames,
                &mut adapter_clips,
            );
            for (view_id, list_frame) in adapter_frames {
                let Some(adapter) = adapter_render.get(&view_id) else {
                    continue;
                };
                populate_tree_color_state_lists(
                    apk,
                    resources,
                    &theme,
                    &mut cache,
                    &adapter.item_tree,
                );
                for item_tree in adapter.item_trees.values() {
                    populate_tree_color_state_lists(apk, resources, &theme, &mut cache, item_tree);
                }
                let mut row_elements = Vec::new();
                collect_adapter_rows_elements_cached(
                    adapter,
                    list_frame,
                    stacks_from_bottom(&tree, view_id),
                    window_height,
                    Some(resources),
                    Some(&theme),
                    &mut cache,
                    &mut row_elements,
                )?;
                if let Some(parent) = adapter_clips[&view_id].parent {
                    clip_to_parent(&mut row_elements, parent);
                }
                insertions.push((view_id, row_elements));
            }
        }
        if !dynamic_children_by_id.is_empty() {
            let _span = trace::stat_span("perf", "layout expand dynamic addView children");
            let mut dynamic_frames = BTreeMap::new();
            let mut dynamic_clips = ViewFrameClips::new();
            collect_adapter_view_frames_with_clip(
                &tree,
                window_frame,
                ViewFrameClip::default(),
                &dynamic_children_ids,
                &mut dynamic_frames,
                &mut dynamic_clips,
            );
            for (view_id, list_frame) in dynamic_frames {
                let Some(container) = dynamic_children_by_id.get(&view_id) else {
                    continue;
                };
                let mut child_elements = Vec::new();
                collect_dynamic_children_elements_cached(
                    container,
                    find_node(&tree, view_id),
                    list_frame,
                    dynamic_clips[&view_id].scroll,
                    window_height,
                    Some(resources),
                    Some(&theme),
                    &mut cache,
                    &mut child_elements,
                )?;
                if let Some(parent) = dynamic_clips[&view_id].parent {
                    clip_to_parent(&mut child_elements, parent);
                }
                insertions.push((view_id, child_elements));
            }
        }
        // cite: frameworks-base ViewGroup.java#dispatchDraw, buildOrderedChildList
        let mut insertions: Vec<_> = insertions
            .into_iter()
            .map(|(view_id, elements)| {
                let end = subtree_ends.get(&view_id).copied();
                (end.unwrap_or(layout_text_elements.len()), elements)
            })
            .collect();
        insertions.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        for (at, elements) in insertions {
            layout_text_elements.splice(at..at, elements);
        }
        {
            let _span = trace::stat_span("perf", "layout attach drawables");
            attach_drawables_cached(
                apk,
                resources,
                &theme,
                &mut cache,
                &mut layout_text_elements,
            )?;
        }
        {
            // cite: frameworks-base styles_material.xml#TextAppearance.Material
            if let Some(default_color) =
                resolve_theme_default_text_color(apk, resources, &theme, &mut cache)?
            {
                for element in &mut layout_text_elements {
                    if element.text_color.is_none() && !element.text.is_empty() {
                        element.text_color = Some(default_color);
                    }
                }
            }
        }
        lines.extend(render_text_frame_lines(&layout_text_elements));
        text_elements.extend(layout_text_elements);
    }

    Ok(LayoutRenderSummary {
        lines,
        text_elements,
        view_visibilities: visibility_by_id
            .into_iter()
            .map(|(view_id, visibility)| LayoutViewVisibility {
                view_id,
                visibility,
            })
            .collect(),
        scrollable_view_ids,
        placed_views: placed_frames
            .into_iter()
            .map(|(view_id, frame)| {
                let bounds = [frame.x, frame.y, frame.right(), frame.bottom()];
                (view_id as i32, bounds)
            })
            .collect(),
    })
}

fn collect_scrollable_view_ids(node: &ViewNode, in_scroll: bool, ids: &mut BTreeSet<u32>) {
    if in_scroll {
        if let Some(id) = node_id(node) {
            ids.insert(id);
        }
    }

    let child_in_scroll = in_scroll || is_vertical_scroll_container(node);
    for child in &node.children {
        collect_scrollable_view_ids(child, child_in_scroll, ids);
    }
}

fn is_vertical_scroll_container(node: &ViewNode) -> bool {
    node.name.ends_with("ScrollView") && !node.name.ends_with("HorizontalScrollView")
}

fn load_adapter_rows_render(
    apk: &CachedApk,
    table: &std::sync::Arc<resource_table::ResourceTable>,
    theme: &LayoutTheme,
    snapshot: &DexViewSnapshot,
) -> Result<BTreeMap<u32, AdapterRowsRender>> {
    let mut adapter_render = BTreeMap::new();

    for adapter in &snapshot.adapter_rows {
        let Ok(adapter_view_id) = u32::try_from(adapter.adapter_view_id) else {
            continue;
        };
        let Some(item_layout_id) = positive_resource_id(adapter.item_layout_id) else {
            continue;
        };
        let rows = load_rows_render(apk, table, theme, item_layout_id, &adapter.rows)?;
        adapter_render.insert(adapter_view_id, rows);
    }

    Ok(adapter_render)
}

// cite: frameworks-base View.java#onMeasure, resolveSizeAndState
pub(crate) fn measure_adapter_row(
    apk: &CachedApk,
    theme: &LayoutTheme,
    row: &crate::dex_run::DexAdapterRow,
    width_spec: i32,
    height_spec: i32,
) -> Result<Option<(u32, u32)>> {
    let Some(layout_id) = row.layout_id.and_then(positive_resource_id) else {
        return Ok(None);
    };
    let table = apk.required_resources()?;
    let adapter = load_rows_render(apk, &table, theme, layout_id, std::slice::from_ref(row))?;
    let cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(&table));
    let container = adapter_rows_container(&adapter, Some(table.bytes()), Some(theme), &cache)?;
    let row = &container.children[0];
    let measured = |spec: i32, wrap_content: &dyn Fn(u32) -> u32| {
        let size = measure_spec_size(spec).unsigned_abs();
        match spec {
            spec if measure_spec_is_exactly(spec) => size,
            0 => wrap_content(i32::MAX.unsigned_abs()),
            _ => wrap_content(size),
        }
    };
    let width = measured(width_spec, &|available| wrap_content_width(row, available));
    let height = measured(height_spec, &|available| {
        wrap_content_height(row, available, width)
    });
    Ok(Some((width, height)))
}

fn load_rows_render(
    apk: &CachedApk,
    table: &std::sync::Arc<resource_table::ResourceTable>,
    theme: &LayoutTheme,
    item_layout_id: u32,
    adapter_rows: &[crate::dex_run::DexAdapterRow],
) -> Result<AdapterRowsRender> {
    let resources = table.bytes();
    let item_resource = resolve_layout_resource_from_table(table, item_layout_id, theme.config)?;
    let mut item_tree = load_layout_tree(
        apk,
        resources,
        &item_resource,
        theme,
        0,
        &mut BTreeSet::new(),
    )?;
    {
        let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(table));
        apply_style_attributes(&mut item_tree, resources, theme, &mut cache);
        apply_theme_attribute_dimensions(&mut item_tree, resources, theme, &mut cache);
    }

    let mut item_trees = BTreeMap::new();
    item_trees.insert((item_layout_id, BTreeMap::new()), item_tree.clone());
    {
        let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(table));
        for row in adapter_rows {
            let Some(layout) = adapter_row_layout(row) else {
                continue;
            };
            if item_trees.contains_key(&layout) {
                continue;
            }
            let (row_layout_id, container_layouts) = &layout;
            let row_layout_id = *row_layout_id;
            if let Ok(row_resource) =
                resolve_layout_resource_from_table(table, row_layout_id, theme.config)
            {
                if let Ok(mut row_tree) = load_layout_tree(
                    apk,
                    resources,
                    &row_resource,
                    theme,
                    0,
                    &mut BTreeSet::new(),
                ) {
                    splice_container_layouts(
                        &mut row_tree,
                        apk,
                        table,
                        resources,
                        theme,
                        container_layouts,
                        0,
                    )?;
                    apply_style_attributes(&mut row_tree, resources, theme, &mut cache);
                    apply_theme_attribute_dimensions(&mut row_tree, resources, theme, &mut cache);
                    item_trees.insert(layout, row_tree);
                }
            }
        }
    }

    let rows: Vec<AdapterRowRender> = adapter_rows
        .iter()
        .map(|row| AdapterRowRender {
            click_id: row.click_id as u32,
            place: row.place,
            click_targets: row
                .click_targets
                .iter()
                .map(|(view_id, click_id)| (*view_id as u32, *click_id as u32))
                .collect(),
            layout: adapter_row_layout(row),
            background_color: row.background_color,
            texts: row
                .views
                .texts
                .iter()
                .filter_map(|text| {
                    u32::try_from(text.view_id)
                        .ok()
                        .map(|view_id| (view_id, text.text.clone()))
                })
                .collect(),
            images: row
                .views
                .images
                .iter()
                .filter_map(|image| {
                    u32::try_from(image.view_id)
                        .ok()
                        .map(|view_id| (view_id, image.drawable_resource_id))
                })
                .collect(),
            enabled_states: runtime_enabled_by_id(&row.views.enabled_states),
            checked_states: runtime_checked_by_id(&row.views.checked_states),
            visibilities: row
                .views
                .visibilities
                .iter()
                .filter_map(|visibility| {
                    u32::try_from(visibility.view_id)
                        .ok()
                        .map(|view_id| (view_id, visibility.visibility))
                })
                .collect(),
        })
        .collect();

    let image_intrinsic_sizes = adapter_row_image_intrinsic_sizes(apk, resources, theme, &rows)?;

    Ok(AdapterRowsRender {
        item_tree,
        item_trees,
        rows,
        image_intrinsic_sizes,
    })
}

fn adapter_row_layout(row: &crate::dex_run::DexAdapterRow) -> Option<AdapterRowLayout> {
    Some((
        row.layout_id.and_then(positive_resource_id)?,
        row.views
            .container_layouts
            .iter()
            .filter_map(|(container_id, layout_id)| {
                Some((*container_id, positive_resource_id(*layout_id)?))
            })
            .collect(),
    ))
}

fn adapter_row_image_intrinsic_sizes(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    rows: &[AdapterRowRender],
) -> Result<BTreeMap<u32, (u32, u32)>> {
    let mut sizes = BTreeMap::new();
    for row in rows {
        for &resource_id in row.images.values() {
            if let std::collections::btree_map::Entry::Vacant(entry) = sizes.entry(resource_id) {
                if let Some(size) =
                    drawable_intrinsic_pixel_size(apk, resources, resource_id, theme)?
                {
                    entry.insert(size);
                }
            }
        }
    }
    Ok(sizes)
}

pub(crate) fn resolve_theme_color_attribute(
    apk: &CachedApk,
    snapshot: &DexViewSnapshot,
    name: &str,
) -> Result<Option<u32>> {
    let table = apk.required_resources()?;
    let resources = table.bytes();
    let theme = layout_theme_from_snapshot(snapshot);
    let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(&table));

    let Some(attribute_id) = layout_attr_resource_id_cached(resources, &mut cache, name)? else {
        return Ok(None);
    };

    Ok(resolve_layout_theme_color_attribute_cached(
        resources,
        Some(&theme),
        &mut cache,
        attribute_id,
    )
    .ok())
}

// cite: frameworks-base themes_material.xml#textAppearance
// cite: frameworks-base styles_material.xml#TextAppearance.Material
// cite: frameworks-base public-final.xml#textColorPrimary
pub(crate) fn resolve_theme_default_text_color(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
) -> Result<Option<u32>> {
    const ANDROID_ATTR_TEXT_COLOR_PRIMARY: u32 = 0x0101_0036;
    if let Some(primitive) = resolve_layout_theme_attribute_cached(
        resources,
        theme,
        cache,
        ANDROID_ATTR_TEXT_COLOR_PRIMARY,
    ) {
        if let Some(color) =
            resolve_color_primitive_with_state_lists(apk, resources, theme, cache, primitive)?
        {
            return Ok(Some(color));
        }
    }

    Ok(theme.styles.iter().find_map(|style| {
        theme_parent_chain(resources, theme, cache, style.resource_id)
            .into_iter()
            .find_map(android_framework::framework_theme_text_color_primary)
    }))
}

fn resolve_color_primitive_with_state_lists(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    primitive: resource_table::ResourcePrimitive,
) -> Result<Option<u32>> {
    let mut visited_attributes = BTreeSet::new();
    resolve_color_primitive_with_state_lists_inner(
        apk,
        resources,
        theme,
        cache,
        primitive,
        0,
        &mut visited_attributes,
    )
}

fn resolve_color_primitive_with_state_lists_inner(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    primitive: resource_table::ResourcePrimitive,
    attribute_reference_count: usize,
    visited_attributes: &mut BTreeSet<u32>,
) -> Result<Option<u32>> {
    match primitive {
        resource_table::ResourcePrimitive::Color(value)
        | resource_table::ResourcePrimitive::Hex(value) => Ok(Some(value)),
        resource_table::ResourcePrimitive::Integer(value) => Ok(Some(value as u32)),
        // cite: frameworks-base ResourceTypes.cpp#ResTable::resolveReference
        resource_table::ResourcePrimitive::Reference(0) => Ok(None),
        resource_table::ResourcePrimitive::Reference(resource_id) => {
            let primitive = resolve_layout_color_resource_primitive(
                resources,
                cache.table.as_deref(),
                resource_id,
                theme.config,
            )?;
            resolve_color_primitive_with_state_lists_inner(
                apk,
                resources,
                theme,
                cache,
                primitive,
                attribute_reference_count,
                visited_attributes,
            )
        }
        resource_table::ResourcePrimitive::Attribute(attribute_id) => {
            // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
            if attribute_reference_count == MAX_THEME_ATTRIBUTE_REFERENCE_COUNT {
                return Err(FenestraError::new(format!(
                    "layout color state-list attribute 0x{attribute_id:08x} exceeded {MAX_THEME_ATTRIBUTE_REFERENCE_COUNT} references"
                )));
            }
            if !visited_attributes.insert(attribute_id) {
                return Err(FenestraError::new(format!(
                    "layout color state-list attribute reference cycle reached 0x{attribute_id:08x}"
                )));
            }
            let next = resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)
                .ok_or_else(|| {
                    FenestraError::new(format!(
                        "layout color state-list attribute 0x{attribute_id:08x} was not found in active theme"
                    ))
                })?;
            resolve_color_primitive_with_state_lists_inner(
                apk,
                resources,
                theme,
                cache,
                next,
                attribute_reference_count + 1,
                visited_attributes,
            )
        }
        resource_table::ResourcePrimitive::String(path) if path.ends_with(".xml") => {
            color_state_list_default_color(apk, resources, theme, cache, &path)
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
pub(crate) fn test_resolve_color_primitive_with_state_lists(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    primitive: resource_table::ResourcePrimitive,
) -> Result<Option<u32>> {
    let mut cache = LayoutResolutionCache::default();
    resolve_color_primitive_with_state_lists(apk, resources, theme, &mut cache, primitive)
}

// cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
pub(crate) fn color_state_list_default_color(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    path: &str,
) -> Result<Option<u32>> {
    let events = apk.read_xml_events(path)?;

    let mut in_selector = false;
    let mut items: Vec<(bool, XmlValue, f32)> = Vec::new();
    for event in events.iter() {
        match event {
            XmlEvent::Start(element) if element.name == "selector" => {
                in_selector = true;
            }
            XmlEvent::Start(element) if element.name == "item" && in_selector => {
                let has_states = element.attributes.iter().any(|attribute| {
                    !matches!(attribute.name.as_str(), "color" | "alpha" | "lStar")
                        && matches!(attribute.value, XmlValue::Boolean(_) | XmlValue::Integer(_))
                });
                let alpha = element
                    .attribute("alpha")
                    .and_then(|attr| match attr.value {
                        XmlValue::Float(bits) => Some(f32::from_bits(bits)),
                        XmlValue::Integer(v) => Some(v as f32),
                        _ => None,
                    })
                    .unwrap_or(1.0);
                if let Some(color) = element.attribute("color") {
                    items.push((has_states, color.value.clone(), alpha));
                }
            }
            _ => {}
        }
    }

    if items.is_empty() {
        return Ok(None);
    }

    let mut chosen = (&items[0].1, items[0].2);
    for (has_states, value, alpha) in items.iter().skip(1).rev() {
        if !has_states {
            chosen = (value, *alpha);
            break;
        }
    }

    let Some(base_color) =
        resolve_xml_color_value_cached(resources, Some(theme), cache, &chosen.0.clone())?
    else {
        return Ok(None);
    };
    let alpha_mod = chosen.1;
    if (alpha_mod - 1.0).abs() < f32::EPSILON {
        Ok(Some(base_color))
    } else {
        let base_a = ((base_color >> 24) & 0xff) as f32;
        let mod_a = (base_a * alpha_mod + 0.5).clamp(0.0, 255.0) as u32;
        Ok(Some((base_color & 0x00ff_ffff) | (mod_a << 24)))
    }
}

// cite: androidx AppCompatDelegateImpl.java#createSubDecor
// cite: frameworks-base PhoneWindow.java#generateLayout
// cite: frameworks-base themes.xml#windowActionBar, windowNoTitle
pub fn activity_has_decor_action_bar(apk: &CachedApk, snapshot: &DexViewSnapshot) -> bool {
    let Ok(table) = apk.required_resources() else {
        return false;
    };
    let theme = layout_theme_from_snapshot(snapshot);
    crate::theme::theme_has_decor_action_bar_from_table(&table, &theme)
}

// cite: frameworks-base PhoneWindow.java#Window_windowBackground
// cite: androidx themes_base.xml#windowBackground
pub fn activity_window_background_color(
    apk: &CachedApk,
    snapshot: &DexViewSnapshot,
) -> Option<u32> {
    let table = apk.required_resources().ok()?;
    activity_window_background_color_from_table(&table, snapshot)
}

pub fn activity_window_background_color_from_table(
    table: &std::sync::Arc<resource_table::ResourceTable>,
    snapshot: &DexViewSnapshot,
) -> Option<u32> {
    let resources = table.bytes();
    let theme = layout_theme_from_snapshot(snapshot);
    let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(table));
    activity_window_background_color_inner(resources, &theme, &mut cache)
}

pub(crate) fn theme_window_colors(
    apk: &CachedApk,
    theme: &LayoutTheme,
) -> Result<(Option<u32>, Option<u32>)> {
    let table = apk.required_resources()?;
    let resources = table.bytes();
    let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(&table));
    let background = activity_window_background_color_inner(resources, theme, &mut cache);
    let text = resolve_theme_default_text_color(apk, resources, theme, &mut cache)?;
    Ok((background, text))
}

fn activity_window_background_color_inner(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
) -> Option<u32> {
    let attribute_id = android_framework_attr_resource_id("windowBackground")?;
    if let Some(primitive) =
        resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)
    {
        if let Ok(color) = resolve_layout_color_primitive_cached(
            resources,
            theme,
            cache,
            attribute_id,
            primitive,
            0,
        ) {
            return Some(color);
        }
    }

    theme.styles.iter().find_map(|style| {
        theme_parent_chain(resources, theme, cache, style.resource_id)
            .into_iter()
            .find_map(crate::android_framework::framework_theme_window_background)
    })
}

pub fn activity_is_floating(apk: &CachedApk, snapshot: &DexViewSnapshot) -> bool {
    let Ok(table) = apk.required_resources() else {
        return false;
    };

    activity_is_floating_from_table(&table, snapshot)
}

pub fn activity_is_floating_from_table(
    table: &std::sync::Arc<resource_table::ResourceTable>,
    snapshot: &DexViewSnapshot,
) -> bool {
    let theme = layout_theme_from_snapshot(snapshot);
    let mut cache = LayoutResolutionCache::with_table(std::sync::Arc::clone(table));

    snapshot.theme_styles.iter().any(|style| {
        theme_parent_chain(table.bytes(), &theme, &mut cache, style.resource_id)
            .into_iter()
            .any(crate::android_framework::is_floating_window_theme)
    })
}

fn theme_parent_chain(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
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
        match resource.value {
            resource_table::ResourcePrimitive::Bag(bag) => match bag.parent {
                Some(parent) => current = parent,
                None => break,
            },
            _ => break,
        }
    }
    chain
}

pub(crate) fn layout_theme_from_snapshot(snapshot: &DexViewSnapshot) -> LayoutTheme {
    LayoutTheme {
        styles: snapshot
            .theme_styles
            .iter()
            .map(|style| LayoutThemeStyle {
                resource_id: style.resource_id,
                force: style.force,
            })
            .collect(),
        config: layout_resource_config_from_snapshot(snapshot),
    }
}

pub(crate) fn layout_resource_config_from_snapshot(
    snapshot: &DexViewSnapshot,
) -> resource_table::ResourceResolutionConfig {
    resource_table::ResourceResolutionConfig::android_with_display(
        snapshot.resource_sdk_version,
        snapshot.resource_ui_mode,
        snapshot.resource_display_width,
        snapshot.resource_display_height,
    )
}

pub(crate) fn runtime_texts_by_id(snapshot: &DexViewSnapshot) -> BTreeMap<u32, String> {
    snapshot
        .view_texts
        .iter()
        .filter_map(|text| {
            let view_id = u32::try_from(text.view_id).ok()?;
            Some((view_id, text.text.clone()))
        })
        .collect()
}

pub(crate) fn runtime_visibility_by_id(snapshot: &DexViewSnapshot) -> BTreeMap<u32, i32> {
    snapshot
        .view_visibilities
        .iter()
        .filter_map(|visibility| {
            let view_id = u32::try_from(visibility.view_id).ok()?;
            Some((view_id, visibility.visibility))
        })
        .collect()
}

fn runtime_enabled_by_id(states: &[crate::dex_run::DexViewEnabled]) -> BTreeMap<u32, bool> {
    states
        .iter()
        .filter_map(|state| Some((u32::try_from(state.view_id).ok()?, state.enabled)))
        .collect()
}

fn runtime_checked_by_id(states: &[crate::dex_run::DexViewChecked]) -> BTreeMap<u32, bool> {
    states
        .iter()
        .filter_map(|state| Some((u32::try_from(state.view_id).ok()?, state.checked)))
        .collect()
}

pub(crate) fn snapshot_layout_ids(snapshot: &DexViewSnapshot) -> Vec<u32> {
    let mut ids = BTreeSet::new();

    for value in &snapshot.content_layouts {
        if let Some(id) = positive_resource_id(*value) {
            ids.insert(id);
        }
    }

    for value in &snapshot.inflated_layouts {
        if let Some(id) = positive_resource_id(*value) {
            ids.insert(id);
        }
    }

    ids.into_iter().collect()
}

pub(crate) fn positive_resource_id(value: i32) -> Option<u32> {
    if value <= 0 {
        return None;
    }

    Some(value as u32)
}

// cite: frameworks-base ResourcesImpl.java#loadXmlResourceParser
pub(crate) fn resolve_layout_resource_from_table(
    table: &resource_table::ResourceTable,
    layout_id: u32,
    config: resource_table::ResourceResolutionConfig,
) -> Result<ResourceFile> {
    let Some(resource) = table.resolve_file_for_config(layout_id, config)? else {
        return Err(FenestraError::new(format!(
            "layout resource 0x{layout_id:08x} was not found in resources.arsc"
        )));
    };

    Ok(resource)
}

pub(crate) fn resolve_layout_resource(
    resources: &[u8],
    layout_id: u32,
    config: resource_table::ResourceResolutionConfig,
) -> Result<ResourceFile> {
    let Some(resource) =
        resource_table::resolve_resource_file_for_config(resources, layout_id, config)?
    else {
        return Err(FenestraError::new(format!(
            "layout resource 0x{layout_id:08x} was not found in resources.arsc"
        )));
    };

    Ok(resource)
}

pub(crate) fn read_layout_events(
    apk: &CachedApk,
    resource: &ResourceFile,
) -> Result<std::sync::Arc<[XmlEvent]>> {
    apk.read_xml_events(&resource.path).map_err(|error| {
        FenestraError::with_source(
            format!(
                "failed to parse layout XML resource 0x{:08x} at `{}`",
                resource.resource_id, resource.path
            ),
            error,
        )
    })
}

fn attach_drawables_cached(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    elements: &mut [LayoutTextElement],
) -> Result<()> {
    for element in elements {
        let Some(resource_id) = element.drawable_resource_id else {
            continue;
        };
        let mut drawable = load_drawable_resource_from_apk(apk, resources, resource_id, theme)?;
        drawable.tint_color = resolve_layout_drawable_tint_cached(
            resources,
            Some(theme),
            cache,
            element.drawable_tint,
        )?;
        drawable.center_inside = element.drawable_center_inside;
        element.drawable = Some(drawable);
    }

    Ok(())
}

pub(crate) fn attach_image_intrinsic_sizes(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    node: &mut ViewNode,
) -> Result<()> {
    let table = apk
        .resources()?
        .filter(|table| std::ptr::eq(table.bytes(), resources));
    attach_image_intrinsic_sizes_with_table(apk, resources, table.as_deref(), theme, node)
}

fn attach_image_intrinsic_sizes_with_table(
    apk: &CachedApk,
    resources: &[u8],
    table: Option<&resource_table::ResourceTable>,
    theme: &LayoutTheme,
    node: &mut ViewNode,
) -> Result<()> {
    if node.name.ends_with("ImageView") || is_image_button_node(node) {
        if node_intrinsic_image_size(node).is_none() {
            if let Some(resource_id) =
                image_drawable_resource_id_with_table(node, Some(resources), table, theme.config)?
            {
                if let Some((width, height)) =
                    drawable_intrinsic_pixel_size(apk, resources, resource_id, theme)?
                {
                    push_intrinsic_size_attributes(node, width, height);
                }
            }
        }
    }

    for child in &mut node.children {
        attach_image_intrinsic_sizes_with_table(apk, resources, table, theme, child)?;
    }

    Ok(())
}

fn push_intrinsic_size_attributes(node: &mut ViewNode, width: u32, height: u32) {
    for (name, value) in [
        (INTRINSIC_IMAGE_WIDTH_ATTR, width),
        (INTRINSIC_IMAGE_HEIGHT_ATTR, height),
    ] {
        node.attributes.push(ViewAttribute {
            name: name.to_owned(),
            value: value.to_string(),
            typed_value: XmlValue::Integer(value as i32),
            reference: None,
        });
    }
}

fn drawable_intrinsic_pixel_size(
    apk: &CachedApk,
    resources: &[u8],
    resource_id: u32,
    theme: &LayoutTheme,
) -> Result<Option<(u32, u32)>> {
    // cite: frameworks-base Drawable.java#getIntrinsicWidth, getIntrinsicHeight
    if android_framework::color_resource(resource_id).is_some() {
        return Ok(None);
    }
    let resource = match apk.resources()? {
        Some(table) if std::ptr::eq(table.bytes(), resources) => {
            table.resolve_file_for_config(resource_id, theme.config)?
        }
        _ => {
            resource_table::resolve_resource_file_for_config(resources, resource_id, theme.config)?
        }
    };
    let Some(resource) = resource else {
        return Err(FenestraError::new(format!(
            "drawable resource 0x{resource_id:08x} was not found in resources.arsc"
        )));
    };
    if resource.type_name != "drawable" && resource.type_name != "mipmap" {
        return Err(FenestraError::new(format!(
            "resource 0x{resource_id:08x} resolved to type `{}`, expected `drawable` or `mipmap`",
            resource.type_name
        )));
    }
    if resource.path.ends_with(".xml") {
        // cite: frameworks-base VectorDrawable.java#getIntrinsicWidth, getIntrinsicHeight
        return Ok(vector_drawable_intrinsic_size(
            apk,
            resources,
            theme,
            &resource.path,
        ));
    }
    let data = apk.read_required_file(&resource.path)?;
    Ok(png_pixel_size(&data))
}

// cite: frameworks-base VectorDrawable.java#getIntrinsicWidth, getIntrinsicHeight
fn vector_drawable_intrinsic_size(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    path: &str,
) -> Option<(u32, u32)> {
    let events = apk.read_xml_events(path).ok()?;
    let root = events.iter().find_map(|event| match event {
        XmlEvent::Start(element) => Some(element),
        XmlEvent::End(_) => None,
    })?;
    if root.name != "vector" {
        return None;
    }
    let table = apk
        .resources()
        .ok()
        .flatten()
        .filter(|table| std::ptr::eq(table.bytes(), resources));
    let mut cache = match table {
        Some(table) => LayoutResolutionCache::with_table(table),
        None => LayoutResolutionCache::default(),
    };
    let width = vector_axis_intrinsic_px(root, "width", resources, theme, &mut cache)?;
    let height = vector_axis_intrinsic_px(root, "height", resources, theme, &mut cache)?;
    (width > 0 && height > 0).then_some((width, height))
}

fn vector_axis_intrinsic_px(
    element: &crate::binary_xml::XmlStartElement,
    dim_name: &str,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
) -> Option<u32> {
    let attr = element.attribute(dim_name)?;
    match attr.value {
        XmlValue::Dimension(raw) => {
            let px = complex_dimension_to_px(raw);
            (px > 0).then_some(px as u32)
        }
        XmlValue::Integer(px) if px > 0 => Some(px as u32),
        XmlValue::Reference(id) if id != 0 => {
            let px =
                resolve_layout_dimension_resource_inner(resources, Some(theme), cache, id).ok()?;
            (px > 0).then_some(px as u32)
        }
        XmlValue::AttributeReference(attribute_id) => {
            let px = resolve_layout_theme_dimension_attribute_cached(
                resources,
                Some(theme),
                cache,
                attribute_id,
            )
            .ok()?;
            (px > 0).then_some(px as u32)
        }
        _ => None,
    }
}

fn png_pixel_size(data: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if data.len() < 24 || data[0..8] != PNG_SIGNATURE {
        return None;
    }
    let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    (width > 0 && height > 0).then_some((width, height))
}

pub(crate) fn load_drawable_resource_from_apk(
    apk: &CachedApk,
    resources: &[u8],
    resource_id: u32,
    theme: &LayoutTheme,
) -> Result<LayoutDrawable> {
    load_drawable_resource_from_apk_inner(apk, resources, resource_id, theme, 0)
}

fn load_drawable_resource_from_apk_inner(
    apk: &CachedApk,
    resources: &[u8],
    resource_id: u32,
    theme: &LayoutTheme,
    depth: usize,
) -> Result<LayoutDrawable> {
    if depth >= 8 {
        return Err(FenestraError::new(format!(
            "drawable resource 0x{resource_id:08x} exceeded container resolution depth"
        )));
    }
    // cite: frameworks-base ResourcesImpl.java#loadDrawable, isColorDrawable
    if let Some(color) = android_framework::color_resource(resource_id) {
        return Ok(LayoutDrawable {
            resource_id,
            path: String::new(),
            content: crate::ui::ActivityImageContent::Shape(
                crate::ui::ResolvedShapeDrawable::rectangle(color),
            ),
            tint_color: None,
            center_inside: false,
        });
    }
    let table = match apk.resources()? {
        Some(table) if std::ptr::eq(table.bytes(), resources) => Some(table),
        _ => None,
    };
    let resource = match &table {
        Some(table) => table.resolve_file_for_config(resource_id, theme.config)?,
        None => {
            resource_table::resolve_resource_file_for_config(resources, resource_id, theme.config)?
        }
    };
    let Some(resource) = resource else {
        return Err(FenestraError::new(format!(
            "drawable resource 0x{resource_id:08x} was not found in resources.arsc"
        )));
    };
    if resource.type_name != "drawable" && resource.type_name != "mipmap" {
        return Err(FenestraError::new(format!(
            "resource 0x{resource_id:08x} resolved to type `{}`, expected `drawable` or `mipmap`",
            resource.type_name
        )));
    }

    let content = if resource.path.ends_with(".xml") {
        let events = apk.read_xml_events(&resource.path).map_err(|error| {
            FenestraError::with_source(
                format!("failed to parse `{}` as Android binary XML", resource.path),
                error,
            )
        })?;
        // cite: frameworks-base LayerDrawable.java#inflateLayers, updateLayerFromTypedArray
        // cite: frameworks-base RippleDrawable.java#findDrawableByLayerId
        // cite: frameworks-base StateListDrawable.java#inflateChildElements, indexOfStateSet
        // cite: frameworks-base InsetDrawable.java#inflate
        if let Some(xml_layers) =
            extract_xml_drawable_layers_resolved(&events, resources, table.as_ref(), theme)
        {
            if xml_layers.len() > 1
                || xml_layers
                    .first()
                    .is_some_and(|layer| layer.has_explicit_geometry())
            {
                let mut resolved_layers = Vec::with_capacity(xml_layers.len());
                for xml_layer in xml_layers {
                    let layer_content = match xml_layer.target {
                        XmlDrawableContainerTarget::Reference(child_id) => {
                            load_drawable_resource_from_apk_inner(
                                apk,
                                resources,
                                child_id,
                                theme,
                                depth + 1,
                            )?
                            .content
                        }
                        XmlDrawableContainerTarget::Inline(inline_events) => {
                            resolve_inline_xml_drawable(
                                apk,
                                &resource.path,
                                inline_events,
                                resources,
                                table.as_ref(),
                                theme,
                                depth + 1,
                            )?
                        }
                    };
                    resolved_layers.push(crate::ui::ResolvedDrawableLayer {
                        content: layer_content,
                        inset_left: xml_layer.inset_left,
                        inset_top: xml_layer.inset_top,
                        inset_right: xml_layer.inset_right,
                        inset_bottom: xml_layer.inset_bottom,
                        width: xml_layer.width,
                        height: xml_layer.height,
                        gravity: xml_layer.gravity,
                    });
                }
                crate::ui::ActivityImageContent::Layered(resolved_layers)
            } else if let Some(single) = xml_layers.into_iter().next() {
                match single.target {
                    XmlDrawableContainerTarget::Reference(child_id) => {
                        let mut unwrapped = load_drawable_resource_from_apk_inner(
                            apk,
                            resources,
                            child_id,
                            theme,
                            depth + 1,
                        )?;
                        unwrapped.resource_id = resource_id;
                        return Ok(unwrapped);
                    }
                    XmlDrawableContainerTarget::Inline(inline_events) => {
                        resolve_inline_xml_drawable(
                            apk,
                            &resource.path,
                            inline_events,
                            resources,
                            table.as_ref(),
                            theme,
                            depth + 1,
                        )?
                    }
                }
            } else {
                drawable::resolve_xml_drawable(
                    Some(apk),
                    &resource.path,
                    &events,
                    resources,
                    table.as_ref(),
                    theme,
                )?
            }
        } else {
            match unwrap_xml_drawable_container(&events) {
                Some(XmlDrawableContainerTarget::Reference(child_id)) => {
                    let mut unwrapped = load_drawable_resource_from_apk_inner(
                        apk,
                        resources,
                        child_id,
                        theme,
                        depth + 1,
                    )?;
                    unwrapped.resource_id = resource_id;
                    return Ok(unwrapped);
                }
                Some(XmlDrawableContainerTarget::Inline(inline_events)) => {
                    resolve_inline_xml_drawable(
                        apk,
                        &resource.path,
                        inline_events,
                        resources,
                        table.as_ref(),
                        theme,
                        depth + 1,
                    )?
                }
                None => drawable::resolve_xml_drawable(
                    Some(apk),
                    &resource.path,
                    &events,
                    resources,
                    table.as_ref(),
                    theme,
                )?,
            }
        }
    } else {
        crate::ui::ActivityImageContent::Raster(apk.read_required_file(&resource.path)?)
    };

    Ok(LayoutDrawable {
        resource_id,
        path: resource.path,
        content,
        tint_color: None,
        center_inside: false,
    })
}

pub(crate) enum XmlDrawableContainerTarget<'a> {
    Reference(u32),
    Inline(&'a [XmlEvent]),
}

pub(crate) struct XmlDrawableLayerItem<'a> {
    pub(crate) target: XmlDrawableContainerTarget<'a>,
    pub(crate) inset_left: f32,
    pub(crate) inset_top: f32,
    pub(crate) inset_right: f32,
    pub(crate) inset_bottom: f32,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) gravity: i32,
}

impl XmlDrawableLayerItem<'_> {
    fn has_explicit_geometry(&self) -> bool {
        self.inset_left != 0.0
            || self.inset_top != 0.0
            || self.inset_right != 0.0
            || self.inset_bottom != 0.0
            || self.width.is_some()
            || self.height.is_some()
            || self.gravity != 0
    }
}

fn resolve_inline_xml_drawable(
    apk: &CachedApk,
    source: &str,
    events: &[XmlEvent],
    resources: &[u8],
    table: Option<&std::sync::Arc<crate::resource_table::ResourceTable>>,
    theme: &LayoutTheme,
    depth: usize,
) -> Result<crate::ui::ActivityImageContent> {
    if depth >= 8 {
        return Err(FenestraError::new(format!(
            "inline drawable `{source}` exceeded container nesting limit"
        )));
    }
    if let Some(xml_layers) = extract_xml_drawable_layers_resolved(events, resources, table, theme)
    {
        if xml_layers.len() > 1
            || xml_layers
                .first()
                .is_some_and(|layer| layer.has_explicit_geometry())
        {
            let mut resolved_layers = Vec::with_capacity(xml_layers.len());
            for xml_layer in xml_layers {
                let layer_content = match xml_layer.target {
                    XmlDrawableContainerTarget::Reference(child_id) => {
                        load_drawable_resource_from_apk_inner(
                            apk,
                            resources,
                            child_id,
                            theme,
                            depth + 1,
                        )?
                        .content
                    }
                    XmlDrawableContainerTarget::Inline(inline_events) => {
                        resolve_inline_xml_drawable(
                            apk,
                            source,
                            inline_events,
                            resources,
                            table,
                            theme,
                            depth + 1,
                        )?
                    }
                };
                resolved_layers.push(crate::ui::ResolvedDrawableLayer {
                    content: layer_content,
                    inset_left: xml_layer.inset_left,
                    inset_top: xml_layer.inset_top,
                    inset_right: xml_layer.inset_right,
                    inset_bottom: xml_layer.inset_bottom,
                    width: xml_layer.width,
                    height: xml_layer.height,
                    gravity: xml_layer.gravity,
                });
            }
            return Ok(crate::ui::ActivityImageContent::Layered(resolved_layers));
        }
    }
    if let Some(target) = unwrap_xml_drawable_container(events) {
        return match target {
            XmlDrawableContainerTarget::Reference(child_id) => Ok(
                load_drawable_resource_from_apk_inner(apk, resources, child_id, theme, depth + 1)?
                    .content,
            ),
            XmlDrawableContainerTarget::Inline(inner) => {
                resolve_inline_xml_drawable(apk, source, inner, resources, table, theme, depth + 1)
            }
        };
    }
    drawable::resolve_xml_drawable(Some(apk), source, events, resources, table, theme)
}

fn layer_item_dimension_px(
    element: &crate::binary_xml::XmlStartElement,
    name: &str,
    resources: Option<&[u8]>,
    table: Option<&std::sync::Arc<crate::resource_table::ResourceTable>>,
    theme: Option<&LayoutTheme>,
) -> Option<f32> {
    let attr = element.attribute(name)?;
    match attr.value {
        XmlValue::Dimension(raw) => Some(crate::layout_render::complex_dimension_to_px(raw) as f32),
        XmlValue::Integer(px) => Some(px as f32),
        XmlValue::Reference(id) if id != 0 => {
            let config = theme.map(|t| t.config).unwrap_or_default();
            let resolved = if let Some(t) = table {
                t.resolve_value_references_for_config(id, config)
                    .ok()
                    .flatten()
            } else if let Some(res) = resources {
                crate::resource_table::resolve_resource_value_references_for_config(res, id, config)
                    .ok()
                    .flatten()
            } else {
                None
            }?;
            match resolved.value {
                crate::resource_table::ResourcePrimitive::Dimension(raw) => {
                    Some(crate::layout_render::complex_dimension_to_px(raw) as f32)
                }
                crate::resource_table::ResourcePrimitive::Integer(px) => Some(px as f32),
                _ => None,
            }
        }
        XmlValue::AttributeReference(attr_id) if attr_id != 0 => {
            let theme = theme?;
            let res = resources?;
            let mut cache = match table {
                Some(t) => LayoutResolutionCache::with_table(std::sync::Arc::clone(t)),
                None => LayoutResolutionCache::default(),
            };
            let primitive = resolve_layout_theme_attribute_cached(res, theme, &mut cache, attr_id)?;
            match primitive {
                crate::resource_table::ResourcePrimitive::Dimension(raw) => {
                    Some(crate::layout_render::complex_dimension_to_px(raw) as f32)
                }
                crate::resource_table::ResourcePrimitive::Integer(px) => Some(px as f32),
                _ => None,
            }
        }
        _ => None,
    }
}

fn layer_item_gravity(element: &crate::binary_xml::XmlStartElement) -> i32 {
    let Some(attr) = element.attribute("gravity") else {
        return 0;
    };
    match attr.value {
        XmlValue::Integer(v) => v,
        XmlValue::Hex(v) => v as i32,
        _ => 0,
    }
}

// cite: frameworks-base LayerDrawable.java#inflateLayers, updateLayerFromTypedArray
// cite: frameworks-base RippleDrawable.java#findDrawableByLayerId
fn extract_xml_drawable_layers_resolved<'a>(
    events: &'a [XmlEvent],
    resources: &[u8],
    table: Option<&std::sync::Arc<crate::resource_table::ResourceTable>>,
    theme: &LayoutTheme,
) -> Option<Vec<XmlDrawableLayerItem<'a>>> {
    extract_xml_drawable_layers_impl(events, Some(resources), table, Some(theme))
}

fn extract_xml_drawable_layers_impl<'a>(
    events: &'a [XmlEvent],
    resources: Option<&[u8]>,
    table: Option<&std::sync::Arc<crate::resource_table::ResourceTable>>,
    theme: Option<&LayoutTheme>,
) -> Option<Vec<XmlDrawableLayerItem<'a>>> {
    const ANDROID_ID_MASK: u32 = 0x0102_002e;
    let (root_idx, root) = events
        .iter()
        .enumerate()
        .find_map(|(idx, event)| match event {
            XmlEvent::Start(element) => Some((idx, element)),
            XmlEvent::End(_) => None,
        })?;
    if !matches!(root.name.as_str(), "layer-list" | "ripple") {
        return None;
    }
    let is_ripple = root.name == "ripple";
    let mut layers = Vec::new();
    for (item_element, item_slice) in direct_child_elements(events, root_idx) {
        if item_element.name != "item" {
            continue;
        }
        if is_ripple
            && item_element.attribute("id").is_some_and(
                |attr| matches!(attr.value, XmlValue::Reference(id) if id == ANDROID_ID_MASK),
            )
        {
            continue;
        }
        let Some(target) = item_drawable_target(item_element, item_slice) else {
            continue;
        };
        let inset_left = layer_item_dimension_px(item_element, "start", resources, table, theme)
            .or_else(|| layer_item_dimension_px(item_element, "left", resources, table, theme))
            .unwrap_or(0.0);
        let inset_top =
            layer_item_dimension_px(item_element, "top", resources, table, theme).unwrap_or(0.0);
        let inset_right = layer_item_dimension_px(item_element, "end", resources, table, theme)
            .or_else(|| layer_item_dimension_px(item_element, "right", resources, table, theme))
            .unwrap_or(0.0);
        let inset_bottom =
            layer_item_dimension_px(item_element, "bottom", resources, table, theme).unwrap_or(0.0);
        let width = layer_item_dimension_px(item_element, "width", resources, table, theme)
            .filter(|v| *v > 0.0);
        let height = layer_item_dimension_px(item_element, "height", resources, table, theme)
            .filter(|v| *v > 0.0);
        let gravity = layer_item_gravity(item_element);
        layers.push(XmlDrawableLayerItem {
            target,
            inset_left,
            inset_top,
            inset_right,
            inset_bottom,
            width,
            height,
            gravity,
        });
    }
    (!layers.is_empty()).then_some(layers)
}

// cite: frameworks-base LayerDrawable.java#inflateLayers
// cite: frameworks-base RippleDrawable.java#findDrawableByLayerId
// cite: frameworks-base StateListDrawable.java#inflateChildElements, indexOfStateSet
// cite: frameworks-base StateSet.java#stateSetMatches
pub(crate) fn unwrap_xml_drawable_container(
    events: &[XmlEvent],
) -> Option<XmlDrawableContainerTarget<'_>> {
    const ANDROID_ID_MASK: u32 = 0x0102_002e;
    let (root_idx, root) = events
        .iter()
        .enumerate()
        .find_map(|(idx, event)| match event {
            XmlEvent::Start(element) => Some((idx, element)),
            XmlEvent::End(_) => None,
        })?;
    match root.name.as_str() {
        "inset" | "animated-vector" | "rotate" | "scale" | "clip" => {
            if let Some(attr) = root.attribute("drawable") {
                if let XmlValue::Reference(id) = attr.value {
                    if id != 0 {
                        return Some(XmlDrawableContainerTarget::Reference(id));
                    }
                }
            }
            find_inline_drawable_slice(&events[root_idx + 1..])
                .map(XmlDrawableContainerTarget::Inline)
        }
        "layer-list" | "ripple" => {
            let is_ripple = root.name == "ripple";
            let mut chosen = None;
            for (item_element, item_slice) in direct_child_elements(events, root_idx) {
                if item_element.name != "item" {
                    continue;
                }
                if is_ripple
                    && item_element
                        .attribute("id")
                        .is_some_and(|attr| matches!(attr.value, XmlValue::Reference(id) if id == ANDROID_ID_MASK))
                {
                    continue;
                }
                if let Some(target) = item_drawable_target(item_element, item_slice) {
                    chosen = Some(target);
                }
            }
            chosen
        }
        "selector" => {
            let mut fallback = None;
            for (item_element, item_slice) in direct_child_elements(events, root_idx) {
                if item_element.name != "item" {
                    continue;
                }
                let Some(target) = item_drawable_target(item_element, item_slice) else {
                    continue;
                };
                if selector_item_matches_default_state(item_element) {
                    return Some(target);
                }
                if fallback.is_none() {
                    fallback = Some(target);
                }
            }
            fallback
        }
        _ => None,
    }
}

fn direct_child_elements(
    events: &[XmlEvent],
    parent_idx: usize,
) -> Vec<(&crate::binary_xml::XmlStartElement, &[XmlEvent])> {
    let mut result = Vec::new();
    let mut depth = 0usize;
    let mut child_start: Option<(usize, &crate::binary_xml::XmlStartElement)> = None;
    for (offset, event) in events[parent_idx..].iter().enumerate() {
        match event {
            XmlEvent::Start(element) => {
                if depth == 1 {
                    child_start = Some((parent_idx + offset, element));
                }
                depth += 1;
            }
            XmlEvent::End(_) => {
                depth -= 1;
                if depth == 1 {
                    if let Some((start_idx, element)) = child_start.take() {
                        result.push((element, &events[start_idx..=parent_idx + offset]));
                    }
                } else if depth == 0 {
                    break;
                }
            }
        }
    }
    result
}

fn item_drawable_target<'a>(
    item_element: &crate::binary_xml::XmlStartElement,
    item_slice: &'a [XmlEvent],
) -> Option<XmlDrawableContainerTarget<'a>> {
    if let Some(attr) = item_element.attribute("drawable") {
        if let XmlValue::Reference(id) = attr.value {
            if id != 0 {
                return Some(XmlDrawableContainerTarget::Reference(id));
            }
        }
    }
    find_inline_drawable_slice(item_slice.get(1..)?).map(XmlDrawableContainerTarget::Inline)
}

fn find_inline_drawable_slice(events: &[XmlEvent]) -> Option<&[XmlEvent]> {
    for (idx, event) in events.iter().enumerate() {
        if let XmlEvent::Start(element) = event {
            if matches!(
                element.name.as_str(),
                "vector" | "shape" | "inset" | "layer-list" | "selector" | "ripple"
            ) {
                let mut depth = 0usize;
                for (end_idx, inner) in events[idx..].iter().enumerate() {
                    match inner {
                        XmlEvent::Start(_) => depth += 1,
                        XmlEvent::End(_) => {
                            depth -= 1;
                            if depth == 0 {
                                return Some(&events[idx..=idx + end_idx]);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

// cite: frameworks-base StateSet.java#stateSetMatches
pub(crate) fn selector_item_matches_default_state(
    element: &crate::binary_xml::XmlStartElement,
) -> bool {
    for attr in &element.attributes {
        if !attr.name.starts_with("state_") {
            continue;
        }
        let required = match attr.value {
            XmlValue::Boolean(value) => value,
            XmlValue::Integer(value) => value != 0,
            _ => continue,
        };
        let active_in_default = attr.name == "state_enabled";
        if required != active_in_default {
            return false;
        }
    }
    true
}

fn resolve_layout_drawable_tint_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    tint: Option<LayoutDrawableTint>,
) -> Result<Option<u32>> {
    let Some(tint) = tint else {
        return Ok(None);
    };

    match tint {
        LayoutDrawableTint::Color(value) => Ok(Some(value)),
        LayoutDrawableTint::Resource(0) => Ok(None),
        LayoutDrawableTint::Resource(resource_id) => {
            resolve_layout_color_resource_cached(resources, theme, cache, resource_id).map(Some)
        }
        LayoutDrawableTint::Attribute(attribute_id) => {
            resolve_layout_theme_color_attribute_cached(resources, theme, cache, attribute_id)
                .map(Some)
        }
    }
}

#[derive(Default)]
pub(crate) struct LayoutResolutionCache {
    pub(crate) table: Option<std::sync::Arc<resource_table::ResourceTable>>,
    attr_resource_ids: BTreeMap<String, Option<u32>>,
    resource_values: BTreeMap<u32, Option<resource_table::ResourceValue>>,
    style_attributes: BTreeMap<(u32, u32), Option<resource_table::ResourcePrimitive>>,
    color_state_list_colors: BTreeMap<u32, u32>,
}

// cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
fn populate_tree_color_state_lists(
    apk: &CachedApk,
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    node: &ViewNode,
) {
    for attr in &node.attributes {
        let res_id = match attr.typed_value {
            XmlValue::Reference(res_id) if res_id != 0 => Some(res_id),
            XmlValue::AttributeReference(attr_id) if attr_id != 0 => {
                resolve_theme_color_state_list_target_id(resources, theme, cache, attr_id)
            }
            _ => None,
        };
        let Some(res_id) = res_id else {
            continue;
        };
        if res_id == 0 || cache.color_state_list_colors.contains_key(&res_id) {
            continue;
        }
        if let Ok(resource_table::ResourcePrimitive::String(path)) =
            resolve_layout_color_resource_primitive(
                resources,
                cache.table.as_deref(),
                res_id,
                theme.config,
            )
        {
            if path.ends_with(".xml") {
                if let Ok(Some(color)) =
                    color_state_list_default_color(apk, resources, theme, cache, &path)
                {
                    cache.color_state_list_colors.insert(res_id, color);
                }
            }
        }
    }
    for child in &node.children {
        populate_tree_color_state_lists(apk, resources, theme, cache, child);
    }
}

fn resolve_theme_color_state_list_target_id(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    attribute_id: u32,
) -> Option<u32> {
    let mut current = resource_table::ResourcePrimitive::Attribute(attribute_id);
    for _ in 0..20 {
        match current {
            resource_table::ResourcePrimitive::Attribute(attr_id) => {
                current = resolve_layout_theme_attribute_cached(resources, theme, cache, attr_id)?;
            }
            resource_table::ResourcePrimitive::Reference(res_id) if res_id != 0 => {
                return Some(res_id);
            }
            _ => return None,
        }
    }
    None
}

impl LayoutResolutionCache {
    pub(crate) fn with_table(table: std::sync::Arc<resource_table::ResourceTable>) -> Self {
        Self {
            table: Some(table),
            ..Self::default()
        }
    }
}

pub(crate) fn resolve_layout_color_resource_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    resource_id: u32,
) -> Result<u32> {
    resolve_layout_color_resource_inner(resources, theme, cache, resource_id)
}

pub(crate) fn resolve_layout_dimension_resource_inner(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    resource_id: u32,
) -> Result<i32> {
    let config = theme.map(|theme| theme.config).unwrap_or_default();
    let resource = match cache.table.as_deref() {
        Some(table) => table.resolve_value_references_for_config(resource_id, config)?,
        None => resource_table::resolve_resource_value_references_for_config(
            resources,
            resource_id,
            config,
        )?,
    }
    .ok_or_else(|| {
        FenestraError::new(format!(
            "layout dimension resource 0x{resource_id:08x} was not found"
        ))
    })?;

    match resource.value {
        resource_table::ResourcePrimitive::Dimension(value) => Ok(complex_dimension_to_px(value)),
        resource_table::ResourcePrimitive::Integer(value) => Ok(value),
        resource_table::ResourcePrimitive::Attribute(attribute_id) => {
            resolve_layout_theme_dimension_attribute_cached(resources, theme, cache, attribute_id)
        }
        value => Err(FenestraError::new(format!(
            "layout dimension resource 0x{resource_id:08x} has unsupported value {value:?}"
        ))),
    }
}

pub(crate) fn resolve_layout_theme_dimension_attribute_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    attribute_id: u32,
) -> Result<i32> {
    let themed = theme.and_then(|theme| {
        resolve_layout_theme_attribute_cached(resources, theme, cache, attribute_id)
            .map(|primitive| (theme, primitive))
    });
    match themed {
        Some((theme, primitive)) => resolve_layout_dimension_primitive_cached(
            resources,
            theme,
            cache,
            attribute_id,
            primitive,
        ),
        None => android_framework::framework_attr_dimension_px(attribute_id).ok_or_else(|| {
            FenestraError::new(format!(
                "layout dimension attribute 0x{attribute_id:08x} was not found in active theme"
            ))
        }),
    }
}

pub(crate) fn resolve_layout_dimension_primitive_cached(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    attribute_id: u32,
    primitive: resource_table::ResourcePrimitive,
) -> Result<i32> {
    let mut visited_attributes = BTreeSet::from([attribute_id]);
    resolve_layout_dimension_primitive_inner(
        resources,
        theme,
        cache,
        attribute_id,
        primitive,
        0,
        &mut visited_attributes,
    )
}

fn resolve_layout_dimension_primitive_inner(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    origin_attribute_id: u32,
    primitive: resource_table::ResourcePrimitive,
    attribute_reference_count: usize,
    visited_attributes: &mut BTreeSet<u32>,
) -> Result<i32> {
    match primitive {
        resource_table::ResourcePrimitive::Dimension(value) => Ok(complex_dimension_to_px(value)),
        resource_table::ResourcePrimitive::Integer(value) => Ok(value),
        resource_table::ResourcePrimitive::Reference(resource_id) => {
            resolve_layout_dimension_resource_inner(resources, Some(theme), cache, resource_id)
        }
        resource_table::ResourcePrimitive::Attribute(next_attribute_id) => {
            // cite: frameworks-base ResourceTypes.cpp#ResTable::Theme::getAttribute
            if attribute_reference_count == MAX_THEME_ATTRIBUTE_REFERENCE_COUNT {
                return Err(FenestraError::new(format!(
                    "layout dimension attribute 0x{origin_attribute_id:08x} exceeded {MAX_THEME_ATTRIBUTE_REFERENCE_COUNT} references"
                )));
            }
            if !visited_attributes.insert(next_attribute_id) {
                return Err(FenestraError::new(format!(
                    "layout dimension attribute reference cycle reached 0x{next_attribute_id:08x} from 0x{origin_attribute_id:08x}"
                )));
            }
            let Some(value) =
                resolve_layout_theme_attribute_cached(resources, theme, cache, next_attribute_id)
            else {
                return android_framework::framework_attr_dimension_px(next_attribute_id)
                    .ok_or_else(|| {
                        FenestraError::new(format!(
                            "layout dimension attribute 0x{origin_attribute_id:08x} references missing attribute 0x{next_attribute_id:08x}"
                        ))
                    });
            };
            resolve_layout_dimension_primitive_inner(
                resources,
                theme,
                cache,
                origin_attribute_id,
                value,
                attribute_reference_count + 1,
                visited_attributes,
            )
        }
        value => Err(FenestraError::new(format!(
            "layout dimension attribute 0x{origin_attribute_id:08x} has unsupported value {value:?}"
        ))),
    }
}

fn resolve_layout_color_resource_inner(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    resource_id: u32,
) -> Result<u32> {
    if let Some(&color) = cache.color_state_list_colors.get(&resource_id) {
        return Ok(color);
    }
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
    cache: &mut LayoutResolutionCache,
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

#[cfg(test)]
pub(crate) fn resolve_layout_theme_color_attribute(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    attribute_id: u32,
) -> Result<u32> {
    let mut cache = LayoutResolutionCache::default();
    resolve_layout_theme_color_attribute_cached(resources, theme, &mut cache, attribute_id)
}

pub(crate) fn resolve_layout_theme_color_attribute_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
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

    // cite: frameworks-base themes_material.xml#textColorPrimary, textColorSecondary, windowBackground
    if let Some(color) =
        resolve_framework_theme_color_attribute_layout(resources, theme, cache, attribute_id)
    {
        return Ok(color);
    }

    Err(FenestraError::new(format!(
        "layout color attribute 0x{attribute_id:08x} was not found in active theme"
    )))
}

pub(crate) fn resolve_layout_color_primitive_cached(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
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
            // cite: frameworks-base themes_material.xml#textColorPrimary, textColorSecondary, windowBackground
            if let Some(color) = resolve_framework_theme_color_attribute_layout(
                resources,
                theme,
                cache,
                next_attribute_id,
            ) {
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

fn resolve_framework_theme_color_attribute_layout(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &LayoutResolutionCache,
    attribute_id: u32,
) -> Option<u32> {
    let mut theme_cache = match cache.table.as_ref() {
        Some(table) => crate::theme::ThemeResolutionCache::with_table(std::sync::Arc::clone(table)),
        None => crate::theme::ThemeResolutionCache::default(),
    };
    crate::theme::resolve_framework_theme_color_attribute(
        resources,
        theme,
        &mut theme_cache,
        attribute_id,
    )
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
    cache: &mut LayoutResolutionCache,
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
    cache: &mut LayoutResolutionCache,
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

#[cfg(test)]
pub(crate) fn resolve_style_color_attribute(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    style_resource_id: u32,
    attribute_name: &str,
) -> Result<Option<u32>> {
    let mut cache = LayoutResolutionCache::default();
    resolve_style_color_attribute_cached(
        resources,
        theme,
        &mut cache,
        style_resource_id,
        attribute_name,
        false,
    )
}

pub(crate) fn resolve_style_color_attribute_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    style_resource_id: u32,
    attribute_name: &str,
    paint_drawable_background_tint: bool,
) -> Result<Option<u32>> {
    let Some(theme) = theme else {
        return Ok(None);
    };
    let Some(attribute_id) = layout_attr_resource_id_cached(resources, cache, attribute_name)?
    else {
        return Ok(None);
    };
    let Some(value) = resolve_layout_style_attribute_cached(
        resources,
        theme,
        cache,
        style_resource_id,
        attribute_id,
        &mut BTreeSet::new(),
    ) else {
        return Ok(None);
    };

    if attribute_name == "backgroundTint"
        && !paint_drawable_background_tint
        && style_has_drawable_background(resources, Some(theme), cache, style_resource_id)?
    {
        return Ok(None);
    }

    if style_color_attribute_can_reference_drawable(attribute_name)
        && primitive_is_drawable_reference(resources, theme, cache, &value)?
    {
        return Ok(None);
    }

    resolve_layout_color_primitive_cached(resources, theme, cache, attribute_id, value, 0).map(Some)
}

fn style_color_attribute_can_reference_drawable(attribute_name: &str) -> bool {
    matches!(attribute_name, "background" | "foreground")
}

pub(crate) fn style_has_drawable_background(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    style_resource_id: u32,
) -> Result<bool> {
    let Some(theme) = theme else {
        return Ok(false);
    };
    let Some(background_attribute_id) =
        layout_attr_resource_id_cached(resources, cache, "background")?
    else {
        return Ok(false);
    };
    let Some(background) = resolve_layout_style_attribute_cached(
        resources,
        theme,
        cache,
        style_resource_id,
        background_attribute_id,
        &mut BTreeSet::new(),
    ) else {
        return Ok(false);
    };

    primitive_is_drawable_reference(resources, theme, cache, &background)
}

pub(crate) fn primitive_is_drawable_reference(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    primitive: &resource_table::ResourcePrimitive,
) -> Result<bool> {
    primitive_is_drawable_reference_inner(resources, theme, cache, primitive, &mut BTreeSet::new())
}

fn primitive_is_drawable_reference_inner(
    resources: &[u8],
    theme: &LayoutTheme,
    cache: &mut LayoutResolutionCache,
    primitive: &resource_table::ResourcePrimitive,
    visited_attributes: &mut BTreeSet<u32>,
) -> Result<bool> {
    let resource_id = match primitive {
        resource_table::ResourcePrimitive::Reference(resource_id) => *resource_id,
        resource_table::ResourcePrimitive::Attribute(attribute_id) => {
            // cite: frameworks-base themes_material.xml#selectableItemBackground, selectableItemBackgroundBorderless
            if crate::android_framework::is_framework_drawable_theme_attribute(*attribute_id) {
                return Ok(true);
            }
            if !visited_attributes.insert(*attribute_id) {
                return Ok(false);
            }
            let Some(value) =
                resolve_layout_theme_attribute_cached(resources, theme, cache, *attribute_id)
            else {
                return Ok(false);
            };
            return primitive_is_drawable_reference_inner(
                resources,
                theme,
                cache,
                &value,
                visited_attributes,
            );
        }
        _ => return Ok(false),
    };

    resource_id_is_drawable_reference(resources, Some(theme), cache, resource_id)
}

pub(crate) fn resource_id_is_drawable_reference(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    resource_id: u32,
) -> Result<bool> {
    let Some(resource) =
        resolve_layout_resource_value_cached(resources, theme, cache, resource_id)?
    else {
        return Ok(false);
    };

    Ok(matches!(resource.type_name.as_str(), "drawable" | "mipmap"))
}

pub(crate) fn resolve_xml_color_value_cached(
    resources: &[u8],
    theme: Option<&LayoutTheme>,
    cache: &mut LayoutResolutionCache,
    value: &XmlValue,
) -> Result<Option<u32>> {
    match value {
        XmlValue::Color(value) | XmlValue::Hex(value) => Ok(Some(*value)),
        XmlValue::Integer(value) => Ok(Some(*value as u32)),
        XmlValue::Reference(0) => Ok(None),
        XmlValue::Reference(resource_id) => {
            resolve_layout_color_resource_cached(resources, theme, cache, *resource_id).map(Some)
        }
        XmlValue::AttributeReference(attribute_id) => {
            resolve_layout_theme_color_attribute_cached(resources, theme, cache, *attribute_id)
                .map(Some)
        }
        XmlValue::Null
        | XmlValue::String(_)
        | XmlValue::Boolean(_)
        | XmlValue::Float(_)
        | XmlValue::Dimension(_)
        | XmlValue::Fraction(_)
        | XmlValue::Unknown { .. } => Ok(None),
    }
}

pub(crate) fn layout_attr_resource_id_cached(
    resources: &[u8],
    cache: &mut LayoutResolutionCache,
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
        "windowIsFloating" => Some(0x0101_00b6),
        "windowBackground" => Some(0x0101_0054),
        "backgroundDimEnabled" => Some(0x0101_021f),
        _ => None,
    }
}

// cite: frameworks-base ViewGroup.java#addView
// cite: androidx FragmentStateManager.java#createView
fn splice_container_layouts(
    node: &mut ViewNode,
    apk: &CachedApk,
    table: &resource_table::ResourceTable,
    resources: &[u8],
    theme: &LayoutTheme,
    container_layouts_by_id: &BTreeMap<u32, u32>,
    depth: usize,
) -> Result<()> {
    if depth > 8 {
        return Ok(());
    }
    if let Some(view_id) = node_id(node) {
        if let Some(&child_layout_id) = container_layouts_by_id.get(&view_id) {
            if let Ok(resource) =
                resolve_layout_resource_from_table(table, child_layout_id, theme.config)
            {
                if let Ok(events) = read_layout_events(apk, &resource) {
                    if let Ok(child_tree) = load_layout_tree_with_events(
                        apk,
                        resources,
                        &resource,
                        &events,
                        theme,
                        0,
                        &mut BTreeSet::new(),
                    ) {
                        node.children.clear();
                        node.children.push(child_tree);
                    }
                }
            }
        }
    }
    for child in &mut node.children {
        splice_container_layouts(
            child,
            apk,
            table,
            resources,
            theme,
            container_layouts_by_id,
            depth + 1,
        )?;
    }
    Ok(())
}
