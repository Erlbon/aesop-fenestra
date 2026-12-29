use super::*;

pub(crate) fn measure_child_frames(
    parent: &ViewNode,
    frame: LayoutFrame,
) -> Vec<(&ViewNode, LayoutFrame)> {
    if parent.children.is_empty() {
        return Vec::new();
    }

    if let Some(children) = app_placed_children(parent, frame) {
        return children;
    }

    if is_constraint_layout(parent) {
        return measure_constraint_layout_children(parent, frame);
    }

    match linear_layout_orientation(parent) {
        Some(LinearOrientation::Vertical) => measure_vertical_linear_children(parent, frame),
        Some(LinearOrientation::Horizontal) => measure_horizontal_linear_children(parent, frame),
        None => measure_relative_children(parent, frame),
    }
}

// cite: frameworks-base ViewGroup.java#onLayout
// cite: frameworks-base View.java#layout, setFrame
fn app_placed_children(
    parent: &ViewNode,
    frame: LayoutFrame,
) -> Option<Vec<(&ViewNode, LayoutFrame)>> {
    if !is_placed_by_app(parent) {
        return None;
    }
    let children = visible_children(parent).filter_map(|child| {
        let [left, top, right, bottom] = APP_BOUNDS_ATTRS.map(|name| int_attribute(child, name));
        let (left, top) = (left?, top?);
        let child_frame = LayoutFrame {
            x: frame.x.saturating_add(left),
            y: frame.y.saturating_add(top),
            width: length_between(left, right?),
            height: length_between(top, bottom?),
        };
        Some((child, child_frame))
    });
    Some(children.collect())
}

pub(crate) fn is_placed_by_app(node: &ViewNode) -> bool {
    attribute(node, PLACED_BY_APP_ATTR).is_some()
}

pub(crate) fn measure_constraint_layout_children(
    parent: &ViewNode,
    frame: LayoutFrame,
) -> Vec<(&ViewNode, LayoutFrame)> {
    let content = inset_frame(frame, padding_edges(parent));
    let (children, mut frames, mut id_frames) = solve_constraint_children(parent, content);

    resolve_horizontal_constraint_chains(&children, content, &mut frames, &mut id_frames);

    children
        .into_iter()
        .zip(frames)
        .filter(|(child, _)| !is_constraint_guideline(child))
        .collect()
}

// cite: androidx Flow.java#VERTICAL, WRAP_NONE, HORIZONTAL_ALIGN_START, HORIZONTAL_ALIGN_END
const FLOW_VERTICAL: i32 = 1;
const FLOW_WRAP_NONE: i32 = 0;
const FLOW_ALIGN_START: i32 = 0;
const FLOW_ALIGN_END: i32 = 1;

pub(crate) fn find_node(node: &ViewNode, view_id: u32) -> Option<&ViewNode> {
    if node_id(node) == Some(view_id) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_node(child, view_id))
}

// cite: androidx Flow.java#measureNoWrap, createConstraints, setHorizontalAlign
// cite: androidx ConstraintHelper.java#applyLayoutFeatures
pub(crate) fn measure_flow_children(
    container: &crate::dex_run::DexDynamicViewGroup,
    node: &ViewNode,
    frame: LayoutFrame,
) -> BTreeMap<usize, Option<LayoutFrame>> {
    let content = inset_frame(frame, padding_edges(node));
    let (_, _, id_frames) = solve_constraint_children(node, content);
    let mut frames = BTreeMap::new();

    for flow in &container.flows {
        let Some(flow_node) = node
            .children
            .iter()
            .find(|child| node_id(child) == Some(flow.view_id))
        else {
            continue;
        };
        if !is_node_visible(flow_node) {
            frames.extend(flow.children.iter().map(|index| (*index, None)));
            continue;
        }
        let is_column = int_attribute(flow_node, "orientation") == Some(FLOW_VERTICAL)
            && int_attribute(flow_node, "flow_wrapMode").unwrap_or(0) == FLOW_WRAP_NONE;
        if !is_column {
            crate::missing::record(
                "androidx Flow",
                "only a vertical unwrapped Flow is measured",
            );
            continue;
        }

        let members: Vec<(usize, ViewNode)> = flow
            .children
            .iter()
            .map(|&index| (index, &container.children[index]))
            .filter(|(_, view)| view.visibility != ANDROID_VIEW_GONE)
            .map(|(index, view)| (index, dynamic_view_to_view_node(view)))
            .collect();
        let sizes: Vec<(u32, u32)> = members
            .iter()
            .map(|(_, member)| {
                let size = measure_constraint_child(member, content, &BTreeMap::new());
                (size.width, size.height)
            })
            .collect();
        let gap = dimension_attribute(flow_node, "flow_verticalGap").unwrap_or(0);
        let width = sizes.iter().map(|size| size.0).max().unwrap_or(0);
        let height = sizes.iter().map(|size| size.1).sum::<u32>()
            + gap * sizes.len().saturating_sub(1) as u32;

        let mut sized = flow_node.clone();
        set_integer_attribute(&mut sized, "layout_width", width as i32);
        set_integer_attribute(&mut sized, "layout_height", height as i32);
        let margin_names = [
            "layout_marginLeft",
            "layout_marginTop",
            "layout_marginRight",
            "layout_marginBottom",
        ];
        for (name, margin) in margin_names.into_iter().zip(flow.margins) {
            if let Some(margin) = margin {
                set_integer_attribute(&mut sized, name, margin);
            }
        }
        let column = measure_constraint_child(&sized, content, &id_frames);

        let align = int_attribute(flow_node, "flow_horizontalAlign");
        let mut top = column.y;
        for ((index, _), (member_width, member_height)) in members.iter().zip(sizes) {
            let spare = width - member_width;
            let left = match align {
                Some(FLOW_ALIGN_START) => 0,
                Some(FLOW_ALIGN_END) => spare,
                _ => spare / 2,
            };
            let place = LayoutFrame {
                x: column.x.saturating_add_unsigned(left),
                y: top,
                width: member_width,
                height: member_height,
            };
            let shown = container.children[*index].visibility == ANDROID_VIEW_VISIBLE;
            frames.insert(*index, shown.then_some(place));
            top = top.saturating_add_unsigned(member_height + gap);
        }
    }

    frames
}

// cite: androidx ConstraintLayout.java#onViewAdded, applyConstraintsFromLayoutParams, onLayout
// cite: androidx Guideline.java#Guideline
fn solve_constraint_children(
    parent: &ViewNode,
    content: LayoutFrame,
) -> (Vec<&ViewNode>, Vec<LayoutFrame>, BTreeMap<u32, LayoutFrame>) {
    let children: Vec<&ViewNode> = parent
        .children
        .iter()
        .filter(|child| is_node_visible(child) || is_constraint_guideline(child))
        .collect();
    let mut frames = vec![content; children.len()];
    let mut id_frames = BTreeMap::new();

    for (index, child) in children.iter().enumerate() {
        if let Some(guideline_frame) = measure_constraint_guideline(child, content) {
            frames[index] = guideline_frame;
            if let Some(id) = node_id(child) {
                id_frames.insert(id, guideline_frame);
            }
        }
    }

    for _ in 0..3 {
        for (index, child) in children.iter().enumerate() {
            let child_frame = measure_constraint_guideline(child, content)
                .unwrap_or_else(|| measure_constraint_child(child, content, &id_frames));

            frames[index] = child_frame;
            if let Some(id) = node_id(child) {
                id_frames.insert(id, child_frame);
            }
        }
    }

    (children, frames, id_frames)
}

// cite: androidx Chain.java#applyChainConstraints
fn resolve_horizontal_constraint_chains(
    children: &[&ViewNode],
    content: LayoutFrame,
    frames: &mut [LayoutFrame],
    id_frames: &mut BTreeMap<u32, LayoutFrame>,
) {
    let mut index_by_id = BTreeMap::new();
    for (index, child) in children.iter().enumerate() {
        if let Some(id) = node_id(child) {
            index_by_id.insert(id, index);
        }
    }

    let mut visited = vec![false; children.len()];
    for start_idx in 0..children.len() {
        if visited[start_idx] || is_constraint_guideline(children[start_idx]) {
            continue;
        }
        let head = children[start_idx];
        let starts_at_parent = matches!(
            constraint_reference(head, "layout_constraintStart_toStartOf")
                .or_else(|| constraint_reference(head, "layout_constraintLeft_toLeftOf")),
            Some(ConstraintReference::Parent)
        );
        if !starts_at_parent {
            continue;
        }
        let mut chain = vec![start_idx];
        let mut current_idx = start_idx;
        let mut valid_chain = false;
        while chain.len() <= children.len() {
            let node = children[current_idx];
            let next_ref = constraint_reference(node, "layout_constraintEnd_toStartOf")
                .or_else(|| constraint_reference(node, "layout_constraintRight_toLeftOf"));
            match next_ref {
                Some(ConstraintReference::View(next_id)) => {
                    let Some(&next_idx) = index_by_id.get(&next_id) else {
                        break;
                    };
                    if chain.contains(&next_idx) {
                        break;
                    }
                    let back_ref =
                        constraint_reference(children[next_idx], "layout_constraintStart_toEndOf")
                            .or_else(|| {
                                constraint_reference(
                                    children[next_idx],
                                    "layout_constraintLeft_toRightOf",
                                )
                            });
                    if node_id(node)
                        .is_none_or(|id| back_ref != Some(ConstraintReference::View(id)))
                    {
                        break;
                    }
                    chain.push(next_idx);
                    current_idx = next_idx;
                }
                _ => {
                    let ends_at_parent = matches!(
                        constraint_reference(node, "layout_constraintEnd_toEndOf").or_else(|| {
                            constraint_reference(node, "layout_constraintRight_toRightOf")
                        }),
                        Some(ConstraintReference::Parent)
                    );
                    if ends_at_parent && chain.len() >= 2 {
                        valid_chain = true;
                    }
                    break;
                }
            }
        }
        if !valid_chain {
            continue;
        }
        let total_margins: u32 = chain
            .iter()
            .map(|&idx| margin_edges(children[idx]).horizontal())
            .sum();
        let mut fixed_width = 0u32;
        let mut match_constraint_count = 0u32;
        for &idx in &chain {
            if signed_dimension_attribute(children[idx], "layout_width") == Some(0) {
                match_constraint_count += 1;
            } else {
                fixed_width = fixed_width.saturating_add(frames[idx].width);
            }
        }
        if match_constraint_count == 0 {
            continue;
        }
        let remaining = content
            .width
            .saturating_sub(total_margins)
            .saturating_sub(fixed_width);
        let each_width = remaining / match_constraint_count;
        let mut cursor_x = content.x;
        for &idx in &chain {
            visited[idx] = true;
            let margins = margin_edges(children[idx]);
            cursor_x = cursor_x.saturating_add_unsigned(margins.left);
            let width = if signed_dimension_attribute(children[idx], "layout_width") == Some(0) {
                each_width
            } else {
                frames[idx].width
            };
            frames[idx].x = cursor_x;
            frames[idx].width = width;
            if let Some(id) = node_id(children[idx]) {
                id_frames.insert(id, frames[idx]);
            }
            cursor_x = cursor_x
                .saturating_add_unsigned(width)
                .saturating_add_unsigned(margins.right);
        }
    }
}

pub(crate) fn measure_constraint_guideline(
    node: &ViewNode,
    parent: LayoutFrame,
) -> Option<LayoutFrame> {
    if !is_constraint_guideline(node) {
        return None;
    }

    let horizontal = int_attribute(node, "orientation").unwrap_or(0) == 0;
    let percent = float_attribute(node, "layout_constraintGuide_percent");
    let begin = dimension_attribute(node, "layout_constraintGuide_begin");
    let end = dimension_attribute(node, "layout_constraintGuide_end");

    if horizontal {
        let y = if let Some(percent) = percent {
            parent
                .y
                .saturating_add_unsigned(((parent.height as f32) * percent).round() as u32)
        } else if let Some(begin) = begin {
            parent.y.saturating_add_unsigned(begin)
        } else if let Some(end) = end {
            parent
                .y
                .saturating_add_unsigned(parent.height.saturating_sub(end))
        } else {
            parent.y
        };

        return Some(LayoutFrame {
            x: parent.x,
            y,
            width: parent.width,
            height: 0,
        });
    }

    let x = if let Some(percent) = percent {
        parent
            .x
            .saturating_add_unsigned(((parent.width as f32) * percent).round() as u32)
    } else if let Some(begin) = begin {
        parent.x.saturating_add_unsigned(begin)
    } else if let Some(end) = end {
        parent
            .x
            .saturating_add_unsigned(parent.width.saturating_sub(end))
    } else {
        parent.x
    };

    Some(LayoutFrame {
        x,
        y: parent.y,
        width: 0,
        height: parent.height,
    })
}

pub(crate) fn measure_constraint_child(
    child: &ViewNode,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
) -> LayoutFrame {
    let margins = margin_edges(child);
    let left = constraint_left(child, parent, id_frames, margins);
    let right = constraint_right(child, parent, id_frames, margins);
    let top = constraint_top(child, parent, id_frames, margins);
    let bottom = constraint_bottom(child, parent, id_frames, margins);
    let available_left = left.unwrap_or_else(|| parent.x.saturating_add_unsigned(margins.left));
    let available_right = right.unwrap_or_else(|| {
        parent
            .x
            .saturating_add_unsigned(parent.width)
            .saturating_sub_unsigned(margins.right)
    });
    let available_top = top.unwrap_or_else(|| parent.y.saturating_add_unsigned(margins.top));
    let available_bottom = bottom.unwrap_or_else(|| {
        parent
            .y
            .saturating_add_unsigned(parent.height)
            .saturating_sub_unsigned(margins.bottom)
    });
    let available_width = length_between(available_left, available_right);
    let available_height = length_between(available_top, available_bottom);
    let width =
        constraint_measured_width(child, available_width, left.is_some() && right.is_some());
    let height = constraint_measured_height(
        child,
        available_height,
        width,
        top.is_some() && bottom.is_some(),
    );
    // cite: androidx ConstraintLayout.java#applyConstraintsFromLayoutParams
    let horizontal_bias = float_attribute(child, "layout_constraintHorizontal_bias")
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let vertical_bias = float_attribute(child, "layout_constraintVertical_bias")
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let x = match (left, right) {
        (None, Some(_)) => available_right.saturating_sub_unsigned(width),
        (Some(_), Some(_)) if width < available_width => available_left.saturating_add_unsigned(
            (((available_width - width) as f32) * horizontal_bias).round() as u32,
        ),
        _ => available_left,
    };
    let y = match (top, bottom) {
        (None, Some(_)) => available_bottom.saturating_sub_unsigned(height),
        (Some(_), Some(_)) if height < available_height => available_top.saturating_add_unsigned(
            (((available_height - height) as f32) * vertical_bias).round() as u32,
        ),
        _ => available_top,
    };

    LayoutFrame {
        x,
        y,
        width,
        height,
    }
}

pub(crate) fn constraint_measured_width(
    node: &ViewNode,
    available_width: u32,
    constrained_on_both_sides: bool,
) -> u32 {
    match signed_dimension_attribute(node, "layout_width") {
        Some(0) if constrained_on_both_sides => available_width,
        Some(MATCH_PARENT) | None => available_width,
        Some(0 | WRAP_CONTENT) => wrap_content_width(node, available_width),
        Some(value) if value >= 0 => (value as u32).min(available_width),
        Some(_) => available_width,
    }
}

pub(crate) fn constraint_measured_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
    constrained_on_both_sides: bool,
) -> u32 {
    match signed_dimension_attribute(node, "layout_height") {
        Some(0) if constrained_on_both_sides => available_height,
        Some(MATCH_PARENT) => available_height,
        Some(0 | WRAP_CONTENT) | None => {
            wrap_content_height(node, available_height, measured_width)
        }
        Some(value) if value >= 0 => (value as u32).min(available_height),
        Some(_) => available_height,
    }
}

// cite: frameworks-base TableLayout.java#findLargestCells
// cite: frameworks-base TableRow.java#getColumnsWidths, measureChildBeforeLayout
pub(crate) fn share_table_column_widths(node: &mut ViewNode, available_width: u32) {
    if is_table_layout(node) {
        for name in ["stretchColumns", "shrinkColumns", "collapseColumns"] {
            report_unplaced_table_attribute(node, name);
        }
        let mut column_widths = Vec::new();
        for row in visible_children(node).filter(|child| is_table_row(child)) {
            for (column, cell) in row.children.iter().enumerate() {
                for name in ["layout_column", "layout_span", "layout_gravity"] {
                    report_unplaced_table_attribute(cell, name);
                }
                if column == column_widths.len() {
                    column_widths.push(0);
                }
                if is_node_visible(cell) {
                    let width = match signed_dimension_attribute(cell, "layout_width") {
                        Some(width) if width >= 0 => width as u32,
                        _ => wrap_content_width(cell, available_width),
                    };
                    let width = width.saturating_add(margin_edges(cell).horizontal());
                    column_widths[column] = width.max(column_widths[column]);
                }
            }
        }
        for row in node.children.iter_mut().filter(|child| is_table_row(child)) {
            set_integer_attribute(row, "layout_width", MATCH_PARENT);
            set_integer_attribute(row, "layout_height", WRAP_CONTENT);
            for (cell, column_width) in row.children.iter_mut().zip(&column_widths) {
                let width = column_width.saturating_sub(margin_edges(cell).horizontal());
                set_integer_attribute(cell, "layout_width", width as i32);
            }
        }
    }

    for child in &mut node.children {
        share_table_column_widths(child, available_width);
    }
}

fn report_unplaced_table_attribute(node: &ViewNode, name: &str) {
    if attribute(node, name).is_some() {
        crate::missing::record(
            &format!("android.widget.TableLayout {name}"),
            "the table is laid out without it",
        );
    }
}

pub(crate) fn measure_vertical_linear_children(
    parent: &ViewNode,
    frame: LayoutFrame,
) -> Vec<(&ViewNode, LayoutFrame)> {
    let padding = padding_edges(parent);
    let content = inset_frame(frame, padding);
    let parent_gravity = int_attribute(parent, "gravity").unwrap_or(0);
    let children: Vec<&ViewNode> = visible_children(parent).collect();

    let width_of = |child: &ViewNode| {
        let margins = margin_edges(child);
        measured_width(child, content.width.saturating_sub(margins.horizontal()))
    };
    let wraps_height = signed_dimension_attribute(parent, "layout_height") == Some(WRAP_CONTENT)
        && layout_weight(parent) == 0.0;
    let natural_height = |child: &ViewNode, available: u32| {
        if wraps_height {
            at_most_height(child, available, width_of(child))
        } else {
            measured_height(child, available, width_of(child))
        }
    };
    let heights = if parent.name.ends_with("AlertDialogLayout") {
        alert_dialog_panel_heights(&children, content.height, natural_height)
    } else {
        linear_child_lengths(
            parent,
            &children,
            content.height,
            "layout_height",
            Edges::vertical,
            natural_height,
        )
    };
    let total_length = heights
        .iter()
        .zip(&children)
        .fold(0u32, |total, (height, child)| {
            total
                .saturating_add(*height)
                .saturating_add(margin_edges(child).vertical())
        });
    let remaining = content.height.saturating_sub(total_length);

    // cite: frameworks-base LinearLayout.java#layoutVertical
    let mut cursor_y = content.y;
    match parent_gravity & 0x0000_0070 {
        0x0000_0050 => cursor_y = content.y.saturating_add_unsigned(remaining),
        0x0000_0010 => cursor_y = content.y.saturating_add_unsigned(remaining / 2),
        _ => {}
    }
    let mut result = Vec::with_capacity(children.len());
    for (child, height) in children.into_iter().zip(heights) {
        let margins = margin_edges(child);
        let width = width_of(child);
        let mut x = content.x.saturating_add_unsigned(margins.left);
        if should_center_horizontally(child, parent_gravity) {
            x = centered_position(content.x, content.width, width, margins.left, margins.right);
        }

        let y = cursor_y.saturating_add_unsigned(margins.top);
        result.push((
            child,
            LayoutFrame {
                x,
                y,
                width,
                height,
            },
        ));
        cursor_y = y
            .saturating_add_unsigned(height)
            .saturating_add_unsigned(margins.bottom);
    }

    result
}

// cite: frameworks-base LinearLayout.java#measureVertical, measureHorizontal
// cite: frameworks-base ViewGroup.java#getChildMeasureSpec
fn linear_child_lengths(
    parent: &ViewNode,
    children: &[&ViewNode],
    available: u32,
    size_attribute: &str,
    margins_along: impl Fn(Edges) -> u32,
    natural_length: impl Fn(&ViewNode, u32) -> u32,
) -> Vec<u32> {
    let mut lengths = Vec::with_capacity(children.len());
    let mut total_length = 0u32;
    let mut total_weight = 0.0f32;
    for child in children {
        let weight = layout_weight(child);
        let margins = margins_along(margin_edges(child));
        total_weight += weight;
        let uses_excess_space =
            weight > 0.0 && signed_dimension_attribute(child, size_attribute) == Some(0);
        let length = if uses_excess_space {
            0
        } else {
            let used = if total_weight == 0.0 { total_length } else { 0 };
            natural_length(
                child,
                available.saturating_sub(used).saturating_sub(margins),
            )
        };
        total_length = total_length.saturating_add(length).saturating_add(margins);
        lengths.push(length);
    }

    let mut remaining_excess = i64::from(available) - i64::from(total_length);
    let mut remaining_weight = float_attribute(parent, "weightSum")
        .filter(|sum| *sum > 0.0)
        .unwrap_or(total_weight);
    for (child, length) in children.iter().zip(&mut lengths) {
        let weight = layout_weight(child);
        if weight > 0.0 {
            let share = (weight * remaining_excess as f32 / remaining_weight) as i64;
            remaining_excess -= share;
            remaining_weight -= weight;
            *length = (i64::from(*length) + share).clamp(0, u32::MAX.into()) as u32;
        }
    }
    lengths
}

// cite: frameworks-base AlertDialogLayout.java#tryOnMeasure
fn alert_dialog_panel_heights(
    children: &[&ViewNode],
    available: u32,
    natural_height: impl Fn(&ViewNode, u32) -> u32,
) -> Vec<u32> {
    let mut heights: Vec<u32> = children
        .iter()
        .map(|child| natural_height(child, available))
        .collect();
    let middle_panel = children
        .iter()
        .position(|child| child.name.ends_with("FrameLayout"));
    if let Some(index) = middle_panel {
        let total_height = heights
            .iter()
            .zip(children)
            .map(|(height, child)| height + margin_edges(child).vertical())
            .sum::<u32>();
        heights[index] = heights[index].saturating_sub(total_height.saturating_sub(available));
    }
    heights
}

pub(crate) fn measure_horizontal_linear_children(
    parent: &ViewNode,
    frame: LayoutFrame,
) -> Vec<(&ViewNode, LayoutFrame)> {
    let padding = padding_edges(parent);
    let content = inset_frame(frame, padding);
    let parent_gravity = int_attribute(parent, "gravity").unwrap_or(0);
    let children: Vec<&ViewNode> = visible_children(parent).collect();

    let widths = linear_child_lengths(
        parent,
        &children,
        content.width,
        "layout_width",
        Edges::horizontal,
        measured_width,
    );
    let total_length = widths
        .iter()
        .zip(&children)
        .fold(0u32, |total, (width, child)| {
            total
                .saturating_add(*width)
                .saturating_add(margin_edges(child).horizontal())
        });
    let remaining = content.width.saturating_sub(total_length);

    // cite: frameworks-base LinearLayout.java#layoutHorizontal
    let mut cursor_x = content.x;
    match parent_gravity & 0x0000_0007 {
        0x0000_0005 => cursor_x = content.x.saturating_add_unsigned(remaining),
        0x0000_0001 => cursor_x = content.x.saturating_add_unsigned(remaining / 2),
        _ => {}
    }
    let mut result = Vec::with_capacity(children.len());
    for (child, width) in children.into_iter().zip(widths) {
        let margins = margin_edges(child);
        let available_height = content.height.saturating_sub(margins.vertical());
        let height = measured_height(child, available_height, width);
        let x = cursor_x.saturating_add_unsigned(margins.left);
        let mut y = content.y.saturating_add_unsigned(margins.top);
        if should_center_vertically(child, parent_gravity) {
            y = centered_position(
                content.y,
                content.height,
                height,
                margins.top,
                margins.bottom,
            );
        }

        result.push((
            child,
            LayoutFrame {
                x,
                y,
                width,
                height,
            },
        ));
        cursor_x = x
            .saturating_add_unsigned(width)
            .saturating_add_unsigned(margins.right);
    }

    result
}

pub(crate) fn measure_relative_children(
    parent: &ViewNode,
    frame: LayoutFrame,
) -> Vec<(&ViewNode, LayoutFrame)> {
    let padding = padding_edges(parent);
    let content = inset_frame(frame, padding);
    let mut id_frames = BTreeMap::new();
    let mut children = Vec::new();

    let parent_is_horizontal_scroll = parent.name.ends_with("HorizontalScrollView");
    let parent_is_toolbar = is_toolbar(parent);
    for child in visible_children(parent) {
        let mut child_frame = measure_relative_child(child, content, &id_frames);
        if parent_is_horizontal_scroll && child_frame.width < content.width {
            let gravity = int_attribute(child, "layout_gravity")
                .or_else(|| int_attribute(child, "gravity"))
                .unwrap_or(0);
            if gravity & 0x0000_0007 == 0x0000_0005 {
                let margins = margin_edges(child);
                child_frame.x = content
                    .x
                    .saturating_add_unsigned(content.width)
                    .saturating_sub_unsigned(margins.right)
                    .saturating_sub_unsigned(child_frame.width);
            }
        }
        // cite: androidx Toolbar.java#onLayout, getChildTop, getChildVerticalGravity, mGravity
        if parent_is_toolbar && child_frame.height < content.height {
            let child_vgrav = int_attribute(child, "layout_gravity").unwrap_or(0) & 0x0000_0070;
            if child_vgrav == 0 {
                let toolbar_vgrav =
                    int_attribute(parent, "gravity").unwrap_or(0x0000_0010) & 0x0000_0070;
                let margins = margin_edges(child);
                match toolbar_vgrav {
                    0x0000_0030 => {}
                    0x0000_0050 => {
                        child_frame.y = content
                            .y
                            .saturating_add_unsigned(content.height)
                            .saturating_sub_unsigned(margins.bottom)
                            .saturating_sub_unsigned(child_frame.height);
                    }
                    _ => {
                        child_frame.y = centered_position(
                            content.y,
                            content.height,
                            child_frame.height,
                            margins.top,
                            margins.bottom,
                        );
                    }
                }
            }
        }

        if let Some(id) = node_id(child) {
            id_frames.insert(id, child_frame);
        }

        children.push((child, child_frame));
    }

    children
}

pub(crate) fn measure_relative_child(
    child: &ViewNode,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
) -> LayoutFrame {
    let margins = margin_edges(child);
    let available_width = parent.width.saturating_sub(margins.horizontal());
    let available_height = parent.height.saturating_sub(margins.vertical());

    // cite: frameworks-base RelativeLayout.java#LEFT_OF, RIGHT_OF
    let right_of_anchor = reference_attribute(child, "layout_toRightOf")
        .or_else(|| reference_attribute(child, "layout_toEndOf"))
        .and_then(|id| id_frames.get(&id))
        .map(|frame| {
            frame
                .x
                .saturating_add_unsigned(frame.width)
                .saturating_add_unsigned(margins.left)
        });
    let left_of_anchor = reference_attribute(child, "layout_toLeftOf")
        .or_else(|| reference_attribute(child, "layout_toStartOf"))
        .and_then(|id| id_frames.get(&id))
        .map(|frame| frame.x.saturating_sub_unsigned(margins.right));

    let width = match (right_of_anchor, left_of_anchor) {
        (Some(left), Some(right)) => length_between(left, right).min(available_width),
        _ => measured_width(child, available_width),
    };
    let height = measured_height(child, available_height, width);
    let mut x = parent.x.saturating_add_unsigned(margins.left);
    let mut y = parent.y.saturating_add_unsigned(margins.top);

    // cite: frameworks-base FrameLayout.java#layoutChildren
    let layout_gravity = int_attribute(child, "layout_gravity").unwrap_or(0);
    if layout_gravity & 0x0000_0007 == 0x0000_0005 {
        x = parent
            .x
            .saturating_add_unsigned(parent.width)
            .saturating_sub_unsigned(margins.right)
            .saturating_sub_unsigned(width);
    }
    if gravity_centers_horizontally(layout_gravity) {
        x = centered_position(parent.x, parent.width, width, margins.left, margins.right);
    }
    if layout_gravity & 0x0000_0070 == 0x0000_0050 {
        y = parent
            .y
            .saturating_add_unsigned(parent.height)
            .saturating_sub_unsigned(margins.bottom)
            .saturating_sub_unsigned(height);
    }
    if layout_gravity & 0x0000_0070 == 0x0000_0010 {
        y = centered_position(parent.y, parent.height, height, margins.top, margins.bottom);
    }

    if bool_attribute(child, "layout_centerInParent")
        || bool_attribute(child, "layout_centerHorizontal")
    {
        x = centered_position(parent.x, parent.width, width, margins.left, margins.right);
    }

    if bool_attribute(child, "layout_centerInParent")
        || bool_attribute(child, "layout_centerVertical")
    {
        y = centered_position(parent.y, parent.height, height, margins.top, margins.bottom);
    }

    if bool_attribute(child, "layout_alignParentEnd")
        || bool_attribute(child, "layout_alignParentRight")
    {
        x = parent
            .x
            .saturating_add_unsigned(parent.width)
            .saturating_sub_unsigned(margins.right)
            .saturating_sub_unsigned(width);
    }

    if bool_attribute(child, "layout_alignParentBottom") {
        y = parent
            .y
            .saturating_add_unsigned(parent.height)
            .saturating_sub_unsigned(margins.bottom)
            .saturating_sub_unsigned(height);
    }

    // cite: frameworks-base RelativeLayout.java#LEFT_OF, RIGHT_OF
    if let Some(left) = right_of_anchor {
        x = left;
    } else if let Some(right) = left_of_anchor {
        x = right.saturating_sub_unsigned(width);
    }

    // cite: frameworks-base RelativeLayout.java#ALIGN_LEFT, ALIGN_RIGHT, ALIGN_START, ALIGN_END
    if let Some(reference) = reference_attribute(child, "layout_alignLeft")
        .or_else(|| reference_attribute(child, "layout_alignStart"))
    {
        if let Some(reference_frame) = id_frames.get(&reference) {
            x = reference_frame.x.saturating_add_unsigned(margins.left);
        }
    }

    if let Some(reference) = reference_attribute(child, "layout_alignRight")
        .or_else(|| reference_attribute(child, "layout_alignEnd"))
    {
        if let Some(reference_frame) = id_frames.get(&reference) {
            x = reference_frame
                .x
                .saturating_add_unsigned(reference_frame.width)
                .saturating_sub_unsigned(width)
                .saturating_sub_unsigned(margins.right);
        }
    }

    // cite: frameworks-base RelativeLayout.java#ALIGN_TOP, ALIGN_BOTTOM
    if let Some(reference) = reference_attribute(child, "layout_alignTop") {
        if let Some(reference_frame) = id_frames.get(&reference) {
            y = reference_frame.y.saturating_add_unsigned(margins.top);
        }
    }

    if let Some(reference) = reference_attribute(child, "layout_alignBottom") {
        if let Some(reference_frame) = id_frames.get(&reference) {
            y = reference_frame
                .y
                .saturating_add_unsigned(reference_frame.height)
                .saturating_sub_unsigned(height)
                .saturating_sub_unsigned(margins.bottom);
        }
    }

    if let Some(reference) = reference_attribute(child, "layout_below") {
        if let Some(reference_frame) = id_frames.get(&reference) {
            y = reference_frame
                .y
                .saturating_add_unsigned(reference_frame.height)
                .saturating_add_unsigned(margins.top);
        }
    }

    if let Some(reference) = reference_attribute(child, "layout_above") {
        if let Some(reference_frame) = id_frames.get(&reference) {
            y = reference_frame
                .y
                .saturating_sub_unsigned(margins.bottom)
                .saturating_sub_unsigned(height);
        }
    }

    LayoutFrame {
        x,
        y,
        width,
        height,
    }
}

fn constraint_left(
    node: &ViewNode,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
    margins: Edges,
) -> Option<i32> {
    if let Some(reference) = constraint_reference(node, "layout_constraintStart_toStartOf")
        .or_else(|| constraint_reference(node, "layout_constraintLeft_toLeftOf"))
    {
        return constraint_reference_left(reference, parent, id_frames)
            .map(|position| position.saturating_add_unsigned(margins.left));
    }

    if let Some(reference) = constraint_reference(node, "layout_constraintStart_toEndOf")
        .or_else(|| constraint_reference(node, "layout_constraintLeft_toRightOf"))
    {
        return constraint_reference_right(reference, parent, id_frames)
            .map(|position| position.saturating_add_unsigned(margins.left));
    }

    None
}

fn constraint_right(
    node: &ViewNode,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
    margins: Edges,
) -> Option<i32> {
    if let Some(reference) = constraint_reference(node, "layout_constraintEnd_toEndOf")
        .or_else(|| constraint_reference(node, "layout_constraintRight_toRightOf"))
    {
        return constraint_reference_right(reference, parent, id_frames)
            .map(|position| position.saturating_sub_unsigned(margins.right));
    }

    if let Some(reference) = constraint_reference(node, "layout_constraintEnd_toStartOf")
        .or_else(|| constraint_reference(node, "layout_constraintRight_toLeftOf"))
    {
        return constraint_reference_left(reference, parent, id_frames)
            .map(|position| position.saturating_sub_unsigned(margins.right));
    }

    None
}

fn constraint_top(
    node: &ViewNode,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
    margins: Edges,
) -> Option<i32> {
    if let Some(reference) = constraint_reference(node, "layout_constraintTop_toTopOf") {
        return constraint_reference_top(reference, parent, id_frames)
            .map(|position| position.saturating_add_unsigned(margins.top));
    }

    if let Some(reference) = constraint_reference(node, "layout_constraintTop_toBottomOf") {
        return constraint_reference_bottom(reference, parent, id_frames)
            .map(|position| position.saturating_add_unsigned(margins.top));
    }

    None
}

fn constraint_bottom(
    node: &ViewNode,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
    margins: Edges,
) -> Option<i32> {
    if let Some(reference) = constraint_reference(node, "layout_constraintBottom_toBottomOf") {
        return constraint_reference_bottom(reference, parent, id_frames)
            .map(|position| position.saturating_sub_unsigned(margins.bottom));
    }

    if let Some(reference) = constraint_reference(node, "layout_constraintBottom_toTopOf") {
        return constraint_reference_top(reference, parent, id_frames)
            .map(|position| position.saturating_sub_unsigned(margins.bottom));
    }

    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConstraintReference {
    Parent,
    View(u32),
}

fn constraint_reference(node: &ViewNode, name: &str) -> Option<ConstraintReference> {
    let attribute = attribute(node, name)?;

    match attribute.typed_value {
        XmlValue::Reference(0) | XmlValue::Integer(0) | XmlValue::Hex(0) => {
            Some(ConstraintReference::Parent)
        }
        XmlValue::Reference(id) => Some(ConstraintReference::View(id)),
        _ => None,
    }
}

fn constraint_reference_left(
    reference: ConstraintReference,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
) -> Option<i32> {
    match reference {
        ConstraintReference::Parent => Some(parent.x),
        ConstraintReference::View(id) => id_frames.get(&id).map(|frame| frame.x),
    }
}

fn constraint_reference_right(
    reference: ConstraintReference,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
) -> Option<i32> {
    match reference {
        ConstraintReference::Parent => Some(parent.x.saturating_add_unsigned(parent.width)),
        ConstraintReference::View(id) => id_frames
            .get(&id)
            .map(|frame| frame.x.saturating_add_unsigned(frame.width)),
    }
}

fn constraint_reference_top(
    reference: ConstraintReference,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
) -> Option<i32> {
    match reference {
        ConstraintReference::Parent => Some(parent.y),
        ConstraintReference::View(id) => id_frames.get(&id).map(|frame| frame.y),
    }
}

fn constraint_reference_bottom(
    reference: ConstraintReference,
    parent: LayoutFrame,
    id_frames: &BTreeMap<u32, LayoutFrame>,
) -> Option<i32> {
    match reference {
        ConstraintReference::Parent => Some(parent.y.saturating_add_unsigned(parent.height)),
        ConstraintReference::View(id) => id_frames
            .get(&id)
            .map(|frame| frame.y.saturating_add_unsigned(frame.height)),
    }
}

pub(crate) fn visible_children(node: &ViewNode) -> impl Iterator<Item = &ViewNode> {
    node.children.iter().filter(|child| is_node_visible(child))
}

pub(crate) fn layout_weight(node: &ViewNode) -> f32 {
    float_attribute(node, "layout_weight")
        .unwrap_or(0.0)
        .max(0.0)
}

pub(crate) fn is_constraint_layout(node: &ViewNode) -> bool {
    node.name.ends_with("ConstraintLayout")
}

pub(crate) fn is_constraint_guideline(node: &ViewNode) -> bool {
    node.name.ends_with("Guideline")
}

pub(crate) fn is_table_layout(node: &ViewNode) -> bool {
    node.name.ends_with("TableLayout")
}

fn is_space(node: &ViewNode) -> bool {
    node.name.rsplit('.').next() == Some("Space")
}

pub(crate) fn is_table_row(node: &ViewNode) -> bool {
    node.name.ends_with("TableRow")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinearOrientation {
    Horizontal,
    Vertical,
}

fn is_toolbar(node: &ViewNode) -> bool {
    node.name.ends_with("Toolbar")
}

pub(crate) fn floating_action_button_size(node: &ViewNode) -> u32 {
    if let Some(custom) = dimension_attribute(node, "fabCustomSize") {
        if custom > 0 {
            return custom;
        }
    }
    if int_attribute(node, "fabSize") == Some(1) {
        return 40;
    }
    56
}

// cite: frameworks-base LinearLayout.java#HORIZONTAL, VERTICAL
// cite: androidx AlertDialogLayout.java#AlertDialogLayout
// cite: androidx ButtonBarLayout.java#ButtonBarLayout
// cite: androidx LinearLayoutCompat.java#LinearLayoutCompat
// cite: frameworks-base TableLayout.java#initTableLayout, measureVertical
fn linear_layout_orientation(node: &ViewNode) -> Option<LinearOrientation> {
    if node.name.ends_with("AppBarLayout")
        || node.name.ends_with("AlertDialogLayout")
        || is_table_layout(node)
    {
        return Some(LinearOrientation::Vertical);
    }
    if is_table_row(node) {
        return Some(LinearOrientation::Horizontal);
    }
    if !node.name.ends_with("LinearLayout")
        && !node.name.ends_with("LinearLayoutCompat")
        && !node.name.ends_with("ButtonBarLayout")
    {
        return None;
    }

    match int_attribute(node, "orientation") {
        Some(1) => Some(LinearOrientation::Vertical),
        _ => Some(LinearOrientation::Horizontal),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Edges {
    pub(crate) left: u32,
    pub(crate) top: u32,
    pub(crate) right: u32,
    pub(crate) bottom: u32,
}

impl Edges {
    pub(crate) fn horizontal(self) -> u32 {
        self.left.saturating_add(self.right)
    }

    fn vertical(self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

// cite: frameworks-base View.java#View_padding, View_paddingHorizontal, View_paddingVertical, View_paddingStart, View_paddingEnd
pub(crate) fn padding_edges(node: &ViewNode) -> Edges {
    let all = dimension_attribute(node, "padding").unwrap_or(0);
    let horizontal = dimension_attribute(node, "paddingHorizontal").unwrap_or(all);
    let vertical = dimension_attribute(node, "paddingVertical").unwrap_or(all);

    Edges {
        left: dimension_attribute(node, "paddingStart")
            .or_else(|| dimension_attribute(node, "paddingLeft"))
            .unwrap_or(horizontal),
        top: dimension_attribute(node, "paddingTop").unwrap_or(vertical),
        right: dimension_attribute(node, "paddingEnd")
            .or_else(|| dimension_attribute(node, "paddingRight"))
            .unwrap_or(horizontal),
        bottom: dimension_attribute(node, "paddingBottom").unwrap_or(vertical),
    }
}

fn margin_edges(node: &ViewNode) -> Edges {
    let all = dimension_attribute(node, "layout_margin").unwrap_or(0);

    Edges {
        left: dimension_attribute(node, "layout_marginLeft")
            .or_else(|| dimension_attribute(node, "layout_marginStart"))
            .unwrap_or(all),
        top: dimension_attribute(node, "layout_marginTop").unwrap_or(all),
        right: dimension_attribute(node, "layout_marginRight")
            .or_else(|| dimension_attribute(node, "layout_marginEnd"))
            .unwrap_or(all),
        bottom: dimension_attribute(node, "layout_marginBottom").unwrap_or(all),
    }
}

fn inset_frame(frame: LayoutFrame, edges: Edges) -> LayoutFrame {
    let x = frame.x.saturating_add_unsigned(edges.left);
    let y = frame.y.saturating_add_unsigned(edges.top);
    let width = frame.width.saturating_sub(edges.horizontal());
    let height = frame.height.saturating_sub(edges.vertical());

    LayoutFrame {
        x,
        y,
        width,
        height,
    }
}

pub(crate) const ADAPTER_ROWS_HEIGHT_ATTR: &str = "aesopfenestraAdapterRowsHeight";
pub(crate) const PLACED_BY_APP_ATTR: &str = "aesopfenestraPlacedByApp";
pub(crate) const APP_BOUNDS_ATTRS: [&str; 4] = [
    "aesopfenestraAppLeft",
    "aesopfenestraAppTop",
    "aesopfenestraAppRight",
    "aesopfenestraAppBottom",
];
pub(crate) const CLICK_LISTENER_ATTR: &str = "aesopfenestraClickListener";
pub(crate) const SURFACE_VIEW_ATTR: &str = "aesopfenestraSurfaceView";
pub(crate) const INTRINSIC_IMAGE_WIDTH_ATTR: &str = "aesopfenestraIntrinsicImageWidth";
pub(crate) const INTRINSIC_IMAGE_HEIGHT_ATTR: &str = "aesopfenestraIntrinsicImageHeight";

pub(crate) fn node_intrinsic_image_size(node: &ViewNode) -> Option<(u32, u32)> {
    let width = attribute_value(node, INTRINSIC_IMAGE_WIDTH_ATTR)?
        .parse()
        .ok()?;
    let height = attribute_value(node, INTRINSIC_IMAGE_HEIGHT_ATTR)?
        .parse()
        .ok()?;
    Some((width, height))
}

pub(crate) fn measured_width(node: &ViewNode, available_width: u32) -> u32 {
    match signed_dimension_attribute(node, "layout_width") {
        Some(MATCH_PARENT) | None => available_width,
        Some(WRAP_CONTENT) => wrap_content_width(node, available_width),
        Some(value) if value >= 0 => (value as u32).min(available_width),
        Some(_) => available_width,
    }
}

pub(crate) fn measured_height(node: &ViewNode, available_height: u32, measured_width: u32) -> u32 {
    match signed_dimension_attribute(node, "layout_height") {
        Some(MATCH_PARENT) => available_height,
        Some(WRAP_CONTENT) | None => wrap_content_height(node, available_height, measured_width),
        Some(value) if value >= 0 => (value as u32).min(available_height),
        Some(_) => available_height,
    }
}

pub(crate) fn wrap_content_width(node: &ViewNode, available_width: u32) -> u32 {
    // cite: frameworks-base Space.java#onMeasure, getDefaultSize2
    if is_space(node) {
        let min_width = dimension_attribute(node, "minWidth").unwrap_or(0);
        return min_width.min(available_width);
    }

    if is_floating_action_button_node(node) {
        return floating_action_button_size(node).min(available_width);
    }

    // cite: frameworks-base ImageView.java#onMeasure, getSuggestedMinimumWidth
    if is_renderable_image(node) && image_resource_id_without_type_check(node).is_some() {
        let padding = padding_edges(node);
        let min_width = dimension_attribute(node, "minWidth").unwrap_or(0);
        let width = if let Some((intrinsic_width, _)) = node_intrinsic_image_size(node) {
            intrinsic_width.saturating_add(padding.horizontal())
        } else {
            DEFAULT_VIEW_HEIGHT.max(padding.horizontal())
        };
        return width.max(min_width).min(available_width);
    }

    if let Some(content) = node_render_content(node, None, None).ok().flatten() {
        return measured_text_width(node, &content.text).min(available_width);
    }

    // cite: frameworks-base LinearLayout.java#measureHorizontal, measureVertical
    match linear_layout_orientation(node) {
        Some(LinearOrientation::Horizontal) => {
            let padding = padding_edges(node);
            let min_width = dimension_attribute(node, "minWidth").unwrap_or(0);
            let content_width = available_width.saturating_sub(padding.horizontal());
            let mut total = 0u32;
            for child in visible_children(node) {
                let margins = margin_edges(child);
                let child_width =
                    measured_width(child, content_width.saturating_sub(margins.horizontal()));
                total = total
                    .saturating_add(child_width)
                    .saturating_add(margins.horizontal());
            }
            return total
                .saturating_add(padding.horizontal())
                .max(min_width)
                .min(available_width);
        }
        Some(LinearOrientation::Vertical) => {
            let padding = padding_edges(node);
            let min_width = dimension_attribute(node, "minWidth").unwrap_or(0);
            let content_width = available_width.saturating_sub(padding.horizontal());
            let mut max_non_match = None;
            let mut max_all = 0u32;
            for child in visible_children(node) {
                let margins = margin_edges(child);
                let fills_width =
                    signed_dimension_attribute(child, "layout_width") == Some(MATCH_PARENT);
                let child_width = if fills_width {
                    wrap_content_width
                } else {
                    measured_width
                };
                let width = child_width(child, content_width.saturating_sub(margins.horizontal()))
                    .saturating_add(margins.horizontal());
                max_all = max_all.max(width);
                if !fills_width {
                    max_non_match = Some(max_non_match.unwrap_or(0u32).max(width));
                }
            }
            let content_max = max_non_match.unwrap_or(max_all);
            return content_max
                .saturating_add(padding.horizontal())
                .max(min_width)
                .min(available_width);
        }
        None => {}
    }

    available_width
}

// cite: frameworks-base View.java#getSuggestedMinimumHeight
pub(crate) fn wrap_content_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
) -> u32 {
    content_height(node, available_height, measured_width)
        .unwrap_or(DEFAULT_VIEW_HEIGHT)
        .max(dimension_attribute(node, "minHeight").unwrap_or(0))
        .min(available_height)
}

// cite: frameworks-base ViewGroup.java#getChildMeasureSpec
// cite: frameworks-base View.java#getDefaultSize
pub(crate) fn at_most_height(node: &ViewNode, available_height: u32, measured_width: u32) -> u32 {
    if signed_dimension_attribute(node, "layout_height") == Some(MATCH_PARENT)
        && content_height(node, available_height, measured_width).is_some()
    {
        return wrap_content_height(node, available_height, measured_width);
    }
    measured_height(node, available_height, measured_width)
}

fn content_height(node: &ViewNode, available_height: u32, measured_width: u32) -> Option<u32> {
    // cite: frameworks-base Space.java#onMeasure, getDefaultSize2
    if is_space(node) {
        let min_height = dimension_attribute(node, "minHeight").unwrap_or(0);
        return Some(min_height.min(available_height));
    }

    if is_floating_action_button_node(node) {
        return Some(floating_action_button_size(node));
    }

    if node_text(node).is_some() || node_accessory(node).is_some() {
        return Some(text_height(node, measured_width));
    }

    // cite: frameworks-base ListView.java#onMeasure, measureHeightOfChildren
    if let Some(rows_height) = dimension_attribute(node, ADAPTER_ROWS_HEIGHT_ATTR) {
        return Some(rows_height.saturating_add(padding_edges(node).vertical()));
    }

    // cite: frameworks-base ImageView.java#onMeasure, getSuggestedMinimumWidth
    if node.name.ends_with("ImageView") || is_image_button_node(node) {
        let padding = padding_edges(node);
        let height =
            if let Some((intrinsic_width, intrinsic_height)) = node_intrinsic_image_size(node) {
                let inner_width = measured_width.saturating_sub(padding.horizontal());
                let content_height = if intrinsic_width > 0 && inner_width < intrinsic_width {
                    (u64::from(intrinsic_height) * u64::from(inner_width)
                        / u64::from(intrinsic_width)) as u32
                } else {
                    intrinsic_height
                };
                content_height.saturating_add(padding.vertical())
            } else if is_image_button_node(node) {
                DEFAULT_VIEW_HEIGHT.max(padding.vertical())
            } else {
                DEFAULT_IMAGE_HEIGHT.max(padding.vertical())
            };
        return Some(height);
    }

    if node.name.ends_with("ProgressBar") {
        return Some(DEFAULT_PROGRESS_HEIGHT);
    }

    match linear_layout_orientation(node) {
        Some(LinearOrientation::Vertical) => {
            return Some(vertical_wrap_content_height(
                node,
                available_height,
                measured_width,
            ));
        }
        Some(LinearOrientation::Horizontal) => {
            return Some(horizontal_wrap_content_height(
                node,
                available_height,
                measured_width,
            ));
        }
        None => {}
    }

    if is_constraint_layout(node) {
        return Some(constraint_wrap_content_height(
            node,
            available_height,
            measured_width,
        ));
    }

    if node.name.ends_with("RelativeLayout") {
        return Some(relative_wrap_content_height(
            node,
            available_height,
            measured_width,
        ));
    }

    // cite: androidx Toolbar.java#onMeasure
    // cite: androidx styles_base.xml#Base.Widget.AppCompat.Toolbar
    // cite: frameworks-base dimens_material.xml#action_bar_default_height_material
    if is_toolbar(node) {
        let padding = padding_edges(node);
        let content_width = measured_width.saturating_sub(padding.horizontal());
        let child_max = visible_children(node)
            .filter(|child| {
                signed_dimension_attribute(child, "layout_height") != Some(MATCH_PARENT)
            })
            .map(|child| {
                let margins = margin_edges(child);
                let child_width =
                    self::measured_width(child, content_width.saturating_sub(margins.horizontal()));
                measured_height(child, available_height, child_width)
                    .saturating_add(margins.vertical())
            })
            .max()
            .unwrap_or(0);
        let min_height = dimension_attribute(node, "minHeight").unwrap_or(56);
        return Some(child_max.saturating_add(padding.vertical()).max(min_height));
    }

    if node.name.ends_with("FrameLayout") || node.name.ends_with("CardView") {
        return frame_wrap_content_height(node, available_height, measured_width);
    }

    None
}

// cite: frameworks-base FrameLayout.java#onMeasure
fn frame_wrap_content_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
) -> Option<u32> {
    let padding = padding_edges(node);
    let content_width = measured_width.saturating_sub(padding.horizontal());
    let inner_available = available_height.saturating_sub(padding.vertical());
    visible_children(node)
        .map(|child| {
            let margins = margin_edges(child);
            let child_width = measured_width_for_wrap_child(child, content_width, margins);
            let child_height = match signed_dimension_attribute(child, "layout_height") {
                Some(MATCH_PARENT) => wrap_content_height(child, inner_available, child_width),
                _ => measured_height(child, inner_available, child_width),
            };
            child_height.saturating_add(margins.vertical())
        })
        .max()
        .map(|tallest| {
            tallest
                .saturating_add(padding.vertical())
                .min(available_height)
        })
}

// cite: frameworks-base RelativeLayout.java#onMeasure
fn relative_wrap_content_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
) -> u32 {
    let padding = padding_edges(node);
    let frame = LayoutFrame {
        x: 0,
        y: 0,
        width: measured_width,
        height: available_height,
    };
    let children = measure_relative_children(node, frame);
    let max_bottom = children
        .iter()
        .map(|(_, child_frame)| length_between(0, child_frame.bottom()))
        .max()
        .unwrap_or(0);

    max_bottom
        .saturating_add(padding.bottom)
        .min(available_height)
}

pub(crate) fn constraint_wrap_content_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
) -> u32 {
    let padding = padding_edges(node);
    let provisional = LayoutFrame {
        x: 0,
        y: 0,
        width: measured_width,
        height: available_height,
    };
    let content = inset_frame(provisional, padding);
    let (children, frames, id_frames) = solve_constraint_children(node, content);
    let mut needed = 0u32;

    for (child, frame) in children.into_iter().zip(frames) {
        if is_constraint_guideline(child) {
            continue;
        }

        let margins = margin_edges(child);
        let top = constraint_top(child, content, &id_frames, margins);
        let top_is_parent = matches!(
            constraint_reference(child, "layout_constraintTop_toTopOf"),
            Some(ConstraintReference::Parent)
        );
        let bottom_to_parent = matches!(
            constraint_reference(child, "layout_constraintBottom_toBottomOf"),
            Some(ConstraintReference::Parent)
        );
        let extent = match top {
            Some(_) if top_is_parent && bottom_to_parent => {
                frame.height.saturating_add(margins.vertical())
            }
            Some(top_position) => length_between(content.y, top_position)
                .saturating_add(frame.height)
                .saturating_add(margins.bottom),
            None => frame.height.saturating_add(margins.vertical()),
        };

        needed = needed.max(extent);
    }

    needed
        .saturating_add(padding.vertical())
        .min(available_height)
}

// cite: frameworks-base LinearLayout.java#measureHorizontal
pub(crate) fn horizontal_wrap_content_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
) -> u32 {
    let padding = padding_edges(node);
    let mut content_max = 0;
    let mut image_max = 0;
    let all_fill_parent = visible_children(node)
        .all(|child| signed_dimension_attribute(child, "layout_height") == Some(MATCH_PARENT));

    let frame = LayoutFrame {
        x: 0,
        y: 0,
        width: measured_width,
        height: available_height,
    };
    for (child, child_frame) in measure_horizontal_linear_children(node, frame) {
        let margins = margin_edges(child).vertical();
        let height = if all_fill_parent {
            at_most_height(
                child,
                available_height.saturating_sub(margins),
                child_frame.width,
            )
        } else if signed_dimension_attribute(child, "layout_height") == Some(MATCH_PARENT) {
            continue;
        } else {
            child_frame.height
        };
        let child_height = height.saturating_add(margins);

        if child.name.ends_with("ImageView") && node_intrinsic_image_size(child).is_none() {
            image_max = image_max.max(child_height);
        } else {
            content_max = content_max.max(child_height);
        }
    }

    let content_height = if content_max > 0 {
        content_max
    } else {
        image_max
    };

    content_height
        .saturating_add(padding.vertical())
        .min(available_height)
}

// cite: frameworks-base LinearLayout.java#measureVertical, useExcessSpace
pub(crate) fn vertical_wrap_content_height(
    node: &ViewNode,
    available_height: u32,
    measured_width: u32,
) -> u32 {
    let padding = padding_edges(node);
    let content_width = measured_width.saturating_sub(padding.horizontal());
    let mut height = padding.vertical();

    for child in visible_children(node) {
        let margins = margin_edges(child);
        let child_width = measured_width_for_wrap_child(child, content_width, margins);
        let uses_excess_space = signed_dimension_attribute(child, "layout_height") == Some(0)
            && layout_weight(child) > 0.0;
        let child_height = if uses_excess_space {
            wrap_content_height(child, available_height, child_width)
        } else {
            at_most_height(child, available_height, child_width)
        };

        height = height
            .saturating_add(margins.top)
            .saturating_add(child_height)
            .saturating_add(margins.bottom);
    }

    height.min(available_height)
}

fn measured_width_for_wrap_child(child: &ViewNode, content_width: u32, margins: Edges) -> u32 {
    measured_width(child, content_width.saturating_sub(margins.horizontal()))
}

// cite: frameworks-base TextView.java#onMeasure, getCompoundPaddingTop, getCompoundPaddingBottom
pub(crate) fn text_height(node: &ViewNode, measured_width: u32) -> u32 {
    let line_height = dimension_attribute(node, "textSize")
        .map(|size| size.saturating_add(10))
        .unwrap_or(DEFAULT_TEXT_HEIGHT);

    // cite: frameworks-base StaticLayout.java#generate
    let padding = compound_padding_edges(node);
    let text_size = dimension_attribute(node, "textSize").unwrap_or(DEFAULT_TEXT_SIZE);
    let line_count = node_text(node)
        .map(|text| {
            crate::skia_renderer::label_line_count(
                &text,
                measured_width.saturating_sub(padding.horizontal()),
                text_size as f32,
            )
            .max(1) as u32
        })
        .unwrap_or(1);
    // cite: frameworks-base TextView.java#setLines, setMinLines, setMaxLines, getDesiredHeight
    let lines_attribute = |name| {
        int_attribute(node, "lines")
            .or_else(|| int_attribute(node, name))
            .and_then(|lines| u32::try_from(lines).ok())
    };
    let line_count = line_count
        .min(lines_attribute("maxLines").unwrap_or(u32::MAX))
        .max(lines_attribute("minLines").unwrap_or(0));

    let mark_height = if node_accessory(node).is_some() {
        CHOICE_MARK_SIZE
    } else {
        0
    };
    line_height
        .saturating_mul(line_count)
        .max(mark_height)
        .saturating_add(padding.vertical())
}

// cite: frameworks-base TextView.java#onMeasure, getCompoundPaddingLeft, getCompoundPaddingRight
// cite: frameworks-base Layout.java#getDesiredWidthWithLimit
// cite: frameworks-base dimens_material.xml#button_padding_horizontal_material
pub(crate) fn measured_text_width(node: &ViewNode, text: &str) -> u32 {
    const BUTTON_HORIZONTAL_PADDING_PX: u32 = 16;
    let text_size = dimension_attribute(node, "textSize").unwrap_or(DEFAULT_TEXT_SIZE);
    let padding = compound_padding_edges(node);
    if is_button_node(node) && !node.name.ends_with("ImageButton") {
        return crate::skia_renderer::measured_button_text_width(text, text_size as f32)
            .saturating_add(padding.horizontal().max(BUTTON_HORIZONTAL_PADDING_PX));
    }

    crate::skia_renderer::measured_label_text_width(text, text_size as f32)
        .saturating_add(padding.horizontal())
}

pub(crate) fn centered_position(
    parent_start: i32,
    parent_size: u32,
    child_size: u32,
    leading_margin: u32,
    trailing_margin: u32,
) -> i32 {
    let available_size = parent_size.saturating_sub(leading_margin.saturating_add(trailing_margin));
    let offset = available_size.saturating_sub(child_size) / 2;

    parent_start
        .saturating_add_unsigned(leading_margin)
        .saturating_add_unsigned(offset)
}

pub(crate) fn should_center_horizontally(node: &ViewNode, parent_gravity: i32) -> bool {
    gravity_centers_horizontally(parent_gravity)
        || int_attribute(node, "layout_gravity")
            .map(gravity_centers_horizontally)
            .unwrap_or(false)
}

pub(crate) fn node_text_alignment(node: &ViewNode) -> LayoutTextAlignment {
    if let Some(alignment) = int_attribute(node, "textAlignment").and_then(text_alignment_value) {
        return alignment;
    }

    if let Some(gravity) = int_attribute(node, "gravity") {
        return gravity_text_alignment(gravity);
    }

    LayoutTextAlignment::Start
}

pub(crate) fn text_alignment_value(value: i32) -> Option<LayoutTextAlignment> {
    match value {
        2 | 5 => Some(LayoutTextAlignment::Start),
        3 | 6 => Some(LayoutTextAlignment::End),
        4 => Some(LayoutTextAlignment::Center),
        _ => None,
    }
}

pub(crate) fn gravity_text_alignment(value: i32) -> LayoutTextAlignment {
    if gravity_centers_horizontally(value) {
        return LayoutTextAlignment::Center;
    }

    match value & 0x0000_0007 {
        0x0000_0005 => LayoutTextAlignment::End,
        _ => LayoutTextAlignment::Start,
    }
}

pub(crate) fn should_center_vertically(node: &ViewNode, parent_gravity: i32) -> bool {
    gravity_centers_vertically(parent_gravity)
        || int_attribute(node, "layout_gravity")
            .map(gravity_centers_vertically)
            .unwrap_or(false)
}

pub(crate) fn gravity_centers_horizontally(value: i32) -> bool {
    value & 0x0000_0007 == 0x0000_0001
}

pub(crate) fn gravity_centers_vertically(value: i32) -> bool {
    value & 0x0000_0070 == 0x0000_0010
}

pub(crate) fn is_node_visible(node: &ViewNode) -> bool {
    node_visibility(node).unwrap_or(ANDROID_VIEW_VISIBLE) == ANDROID_VIEW_VISIBLE
}

pub(crate) fn node_visibility(node: &ViewNode) -> Option<i32> {
    int_attribute(node, "visibility").map(android_visibility_from_layout_value)
}

pub(crate) fn android_visibility_from_layout_value(value: i32) -> i32 {
    match value {
        0 => ANDROID_VIEW_VISIBLE,
        1 => ANDROID_VIEW_INVISIBLE,
        2 => ANDROID_VIEW_GONE,
        4 => ANDROID_VIEW_INVISIBLE,
        8 => ANDROID_VIEW_GONE,
        other => other,
    }
}
