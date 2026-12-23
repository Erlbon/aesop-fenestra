use crate::framework::android::app::impls::drawable_resource_id_from_value;
use crate::framework::android::content::res::impls::bitmap_drawable_resource_id_field;
use crate::framework::prelude::*;

const MAX_DYNAMIC_VIEW_DEPTH: usize = 24;

const DYNAMIC_VIEW_CLICK_ID_BASE: i32 = 0x6E00_0000;
const DYNAMIC_VIEW_CLICK_ID_MASK: i32 = 0x00FF_FFFF;

pub(crate) fn dynamic_view_click_id(object_id: u64) -> i32 {
    DYNAMIC_VIEW_CLICK_ID_BASE | (object_id as i32 & DYNAMIC_VIEW_CLICK_ID_MASK)
}

const WIDGET_TAG_NAMES: &[(&str, &str)] = &[
    ("Landroid/widget/TextView;", "TextView"),
    ("Landroid/widget/EditText;", "EditText"),
    ("Landroid/widget/Button;", "Button"),
    ("Landroid/widget/ImageButton;", "ImageButton"),
    ("Landroid/widget/ImageView;", "ImageView"),
    ("Landroid/widget/LinearLayout;", "LinearLayout"),
    ("Landroid/widget/FrameLayout;", "FrameLayout"),
    ("Landroid/widget/RelativeLayout;", "RelativeLayout"),
    ("Landroid/widget/TableLayout;", "TableLayout"),
    ("Landroid/widget/TableRow;", "TableRow"),
    ("Landroid/widget/ListView;", "ListView"),
    ("Landroid/widget/NumberPicker;", "NumberPicker"),
    ("Landroid/widget/ScrollView;", "ScrollView"),
    ("Landroid/widget/Space;", "Space"),
    (
        "Landroid/widget/HorizontalScrollView;",
        "HorizontalScrollView",
    ),
    ("Landroid/view/ViewGroup;", "ViewGroup"),
    ("Landroid/view/View;", "View"),
];

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base ViewGroup.java#addView, findViewTraversal
    pub(crate) fn dynamic_container_children_snapshot(&self) -> Vec<DexDynamicViewGroup> {
        let reachable = self.window_reachable_view_keys();
        let enforce_reachable = reachable.len() > 1;
        let entries: Vec<(String, Vec<DexValue>)> = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .iter_other()
            .filter(|(key, children)| {
                !children.is_empty() && (!enforce_reachable || reachable.contains(*key))
            })
            .map(|(key, children)| (key.to_owned(), children.clone()))
            .collect();

        let mut result = Vec::new();
        for (key, children) in entries {
            if children.is_empty() {
                continue;
            }
            let Some(view_id) = view_id_from_layout_child_reference_key(&key) else {
                continue;
            };
            if self.container_key_adapts_preference_group(&key) {
                continue;
            }
            let materialized: Vec<DexDynamicView> = children
                .iter()
                .filter_map(|child| self.materialize_dynamic_view(child, 0))
                .collect();
            if materialized.is_empty() {
                continue;
            }
            result.push(DexDynamicViewGroup {
                container_view_id: view_id,
                children: materialized,
            });
        }

        result
    }

    // cite: frameworks-base ViewGroup.java#addView, findViewTraversal
    // cite: androidx FragmentStateManager.java#createView
    pub(crate) fn container_layouts_snapshot(
        &self,
        content_layouts: &[i32],
        inflated_layouts: &[i32],
    ) -> Vec<(u32, i32)> {
        let reachable = self.content_reachable_view_keys();
        let enforce_reachable = reachable.len() > 1;
        let mut result = Vec::new();
        let view = self.framework().view.borrow();
        for (key, children) in view.view_group_children.iter_other() {
            if enforce_reachable && !reachable.contains(key) {
                continue;
            }
            let Some(container_id) = view_id_from_layout_child_reference_key(key) else {
                continue;
            };
            if container_id == ANDROID_CONTENT_VIEW_ID as u32
                || view.adapter_rows.contains_key(&(container_id as i32))
            {
                continue;
            }
            let container_layout_id = key
                .split_once(":layout/")
                .and_then(|(_, rest)| rest.split('/').next())
                .and_then(|id| id.parse::<i32>().ok());
            if let Some(layout_id) = children.iter().rev().find_map(|child| {
                let DexValue::Reference(reference) = child else {
                    return None;
                };
                if reference.contains("/id/") || reference.contains("/node/") {
                    return None;
                }
                let id = layout_id_from_view_value(child)?;
                if id > 0
                    && Some(id) != container_layout_id
                    && (inflated_layouts.contains(&id) || view.inflated_layout_roots.contains(&id))
                    && !content_layouts.contains(&id)
                {
                    Some(id)
                } else {
                    None
                }
            }) {
                result.push((container_id, layout_id));
            }
        }
        result.sort_by_key(|(container_id, _)| *container_id);
        result
    }

    fn materialize_dynamic_view(&self, view: &DexValue, depth: usize) -> Option<DexDynamicView> {
        // cite: frameworks-base LayoutInflater.java#inflate
        if depth > MAX_DYNAMIC_VIEW_DEPTH || !matches!(view, DexValue::Object(_)) {
            return None;
        }
        let class_descriptor = value_class_descriptor(view)?;
        let tag_name = self.widget_tag_name_for_class_descriptor(class_descriptor);

        let text = self
            .read_stored_instance_field(view, &text_view_text_field())
            .and_then(|value| self.char_sequence_text(&value));
        let background_color = self
            .read_stored_instance_field(view, &view_background_field())
            .and_then(|drawable| {
                self.read_stored_instance_field(&drawable, &color_drawable_color_field())
            })
            .and_then(|value| match value {
                DexValue::Int(color) => Some(color as u32),
                _ => None,
            });
        let drawable_resource_id = self
            .read_stored_instance_field(view, &image_view_drawable_field())
            .and_then(|value| match &value {
                DexValue::Reference(_) => drawable_resource_id_from_value(&value),
                DexValue::Object(_) => {
                    match self
                        .read_stored_instance_field(&value, &bitmap_drawable_resource_id_field())
                    {
                        Some(DexValue::Int(resource_id)) => u32::try_from(resource_id).ok(),
                        _ => None,
                    }
                }
                _ => None,
            });
        let visibility = match self.read_stored_instance_field(view, &view_visibility_field()) {
            Some(DexValue::Int(visibility)) => visibility,
            _ => 0,
        };
        let explicit_width =
            match self.read_stored_instance_field(view, &view_minimum_width_field()) {
                Some(DexValue::Int(width)) if width > 0 => Some(width as u32),
                _ => None,
            };
        let explicit_height =
            match self.read_stored_instance_field(view, &view_minimum_height_field()) {
                Some(DexValue::Int(height)) if height > 0 => Some(height as u32),
                _ => None,
            };
        let click_id = match view {
            DexValue::Object(object) if self.view_has_click_binding(view) => {
                Some(dynamic_view_click_id(object.id))
            }
            _ => None,
        };

        let child_refs = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .get(&map_identity_key(view))
            .cloned()
            .unwrap_or_default();
        let children = child_refs
            .iter()
            .filter_map(|child| self.materialize_dynamic_view(child, depth + 1))
            .collect();

        Some(DexDynamicView {
            tag_name,
            text,
            background_color,
            drawable_resource_id,
            visibility,
            explicit_width,
            explicit_height,
            click_id,
            children,
        })
    }

    // cite: androidx RecyclerView.java#setAdapter, mAdapter
    pub(crate) fn container_key_adapts_preference_group(&self, container_key: &str) -> bool {
        container_key
            .strip_prefix("reference:")
            .map(|reference| DexValue::Reference(std::rc::Rc::from(reference)))
            .is_some_and(|container| self.recycler_view_adapts_preference_group(&container))
    }

    // cite: androidx RecyclerView.java#setAdapter, mAdapter
    pub(crate) fn recycler_view_adapts_preference_group(&self, view: &DexValue) -> bool {
        let is_recycler_view = value_class_descriptor(view).is_some_and(|descriptor| {
            self.descriptor_matches_type(descriptor, "Landroidx/recyclerview/widget/RecyclerView;")
        });
        if !is_recycler_view || self.preference_snapshot().is_empty() {
            return false;
        }
        self.raw_fields_of_value(view)
            .unwrap_or_default()
            .iter()
            .any(|(_, value)| self.adapter_adapts_preference_group(value))
    }

    // cite: androidx PreferenceGroupAdapter.java#PreferenceGroupAdapter, mPreferenceGroup
    // cite: androidx PreferenceFragmentCompat.java#onCreateAdapter
    pub(crate) fn adapter_adapts_preference_group(&self, adapter: &DexValue) -> bool {
        if !matches!(adapter, DexValue::Object(_)) {
            return false;
        }
        self.raw_fields_of_value(adapter)
            .unwrap_or_default()
            .iter()
            .any(|(_, value)| {
                matches!(value, DexValue::Object(_))
                    && value_class_descriptor(value).is_some_and(|descriptor| {
                        self.descriptor_matches_type(
                            descriptor,
                            "Landroidx/preference/PreferenceGroup;",
                        )
                    })
            })
    }

    // cite: frameworks-base ViewGroup.java#addView
    pub(crate) fn dynamic_view_click_target(&self, click_id: i32) -> Option<DexValue> {
        self.framework()
            .view
            .borrow()
            .dynamic_view_click_targets
            .get(&click_id)
            .cloned()
    }

    fn widget_tag_name_for_class_descriptor(&self, class_descriptor: &str) -> String {
        let mut current = Some(class_descriptor.to_owned());
        let mut visited = std::collections::HashSet::new();
        while let Some(descriptor) = current {
            if !visited.insert(descriptor.clone()) {
                break;
            }
            if let Some((_, tag)) = WIDGET_TAG_NAMES
                .iter()
                .find(|(candidate, _)| *candidate == descriptor)
            {
                return (*tag).to_owned();
            }
            current = self.superclass_descriptor(&descriptor);
        }
        "View".to_owned()
    }
}

pub(crate) fn view_id_from_layout_child_reference_key(key: &str) -> Option<u32> {
    let rest = key.strip_prefix("reference:")?;
    if !rest.contains(":layout/") {
        return None;
    }
    let (_, view_id) = rest.rsplit_once("/id/")?;
    view_id
        .parse::<i32>()
        .ok()
        .and_then(|id| u32::try_from(id).ok())
}

#[cfg(test)]
mod tests {
    use crate::framework::prelude::*;

    #[test]
    fn view_id_parses_from_a_layout_child_reference_key() {
        assert_eq!(
            view_id_from_layout_child_reference_key(
                "reference:Landroid/widget/LinearLayout;:layout/2130968576/id/2130903045"
            ),
            Some(2130903045)
        );
    }

    #[test]
    fn view_id_is_none_for_non_layout_reference_keys() {
        assert_eq!(
            view_id_from_layout_child_reference_key("reference:content"),
            None
        );
        assert_eq!(view_id_from_layout_child_reference_key("object:12"), None);
    }
}
