use crate::framework::prelude::*;
use crate::framework::FrameworkRegistry;

pub(crate) type PlacedChildren = Vec<(i32, [i32; 4])>;

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base ViewGroup.java#onLayout
    pub(crate) fn is_laid_out_by_app(&self, class_descriptor: &str) -> bool {
        let registry = FrameworkRegistry::global();
        let mut class = class_descriptor.to_owned();
        while !registry.is_framework_class(&class) {
            if class.starts_with("Landroidx/") || class.starts_with("Lcom/google/android/material/")
            {
                return false;
            }
            let Some(superclass) = self.superclass_descriptor(&class) else {
                return false;
            };
            class = superclass;
        }
        class != class_descriptor && class == "Landroid/view/ViewGroup;"
    }

    // cite: frameworks-base LayoutInflater.java#rInflate
    // cite: frameworks-base ViewGroup.java#generateLayoutParams
    pub(crate) fn let_app_generate_layout_params(
        &self,
        group: &DexValue,
        child: &DexValue,
        attrs: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let class = value_class_descriptor(group).unwrap_or_default();
        if !self.is_laid_out_by_app(class) {
            return Ok(());
        }
        let method = DexMethodId {
            class_descriptor: class.to_owned(),
            name: "generateLayoutParams".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LL".to_owned(),
                return_type: "Landroid/view/ViewGroup$LayoutParams;".to_owned(),
                parameters: vec!["Landroid/util/AttributeSet;".to_owned()],
            },
        };
        let Some(resolved) = self.resolve_exact_method_in_class_hierarchy(class, &method)? else {
            return Ok(());
        };
        let arguments = [group.clone(), attrs.clone()];
        match self.execute_method(None, &resolved, Some(&arguments), depth + 1)? {
            DexExecutionResult::Value(params) => {
                self.write_stored_instance_field(child, &view_layout_params_field(), params);
                Ok(())
            }
            result => Err(FenestraError::new(format!(
                "ViewGroup.generateLayoutParams returned no layout parameters\nclass: {class}\nresult: {result}"
            ))),
        }
    }

    // cite: frameworks-base ViewRootImpl.java#performMeasure, performLayout
    pub(crate) fn lay_out_app_view_group(&self, group: &DexValue, depth: usize) -> Result<()> {
        let parent = self
            .framework()
            .view
            .borrow()
            .view_parents
            .get(&map_identity_key(group))
            .cloned();
        let Some(Some([left, top, right, bottom])) =
            parent.and_then(|parent| self.projected_view_place(&parent, group))
        else {
            return Ok(());
        };
        self.measure_view(
            group,
            exact_measure_spec(right - left),
            exact_measure_spec(bottom - top),
            depth,
        )?;
        self.lay_out_view(group, [left, top, right, bottom], depth)?;
        let Err(error) = self.children_placed_by_app(group) else {
            return Ok(());
        };
        if crate::missing::strict_enabled() {
            return Err(error);
        }
        crate::missing::record_from_error_message(&error.to_string());
        Ok(())
    }

    // cite: frameworks-base ViewGroup.java#onLayout
    pub(crate) fn has_projected_contents(&self, view: &DexValue) -> bool {
        layout_id_from_view_value(view).is_some()
            && self.value_matches_type(view, "Landroid/view/ViewGroup;")
            && self.is_nested_in_layout_managed_view(view)
    }

    pub(crate) fn is_nested_in_layout_managed_view(&self, view: &DexValue) -> bool {
        !self.is_layout_managed(view)
            && self
                .view_ancestors(view)
                .iter()
                .any(|ancestor| self.is_layout_managed(ancestor))
    }

    pub(crate) fn is_layout_managed(&self, view: &DexValue) -> bool {
        let key = map_identity_key(view);
        let state = self.framework().view.borrow();
        let mut managed = state.layout_managed_views.iter();
        managed.any(|managed| managed.view_key == key)
    }

    // cite: frameworks-base View.java#getParent
    pub(crate) fn view_ancestors(&self, view: &DexValue) -> Vec<DexValue> {
        let state = self.framework().view.borrow();
        let parent_of = |view: &DexValue| state.view_parents.get(&map_identity_key(view)).cloned();
        std::iter::successors(parent_of(view), parent_of)
            .take(MAX_INVOCATION_DEPTH)
            .collect()
    }

    // cite: frameworks-base View.java#updateDisplayListIfDirty, computeScroll
    pub(crate) fn compute_app_view_group_scroll(
        &self,
        group: &DexValue,
        depth: usize,
    ) -> Result<()> {
        self.execute_optional_view_void_method(
            group,
            "computeScroll",
            Vec::new(),
            vec![group.clone()],
            depth,
        )?;
        Ok(())
    }

    pub(crate) fn app_placed_children_snapshot(
        &self,
        groups: &[DexRuntimeViewRoot],
    ) -> Vec<(i32, PlacedChildren)> {
        groups
            .iter()
            .filter(|group| self.is_laid_out_by_app(&group.class_descriptor))
            .filter_map(|group| {
                let view = runtime_view_root_value(group)?;
                if self.read_view_bound(&view, "right") <= self.read_view_bound(&view, "left") {
                    return None;
                }
                let children = self.children_placed_by_app(&view).ok()?;
                Some((self.view_id_from_value(&view)?, children))
            })
            .collect()
    }

    fn children_placed_by_app(&self, group: &DexValue) -> Result<PlacedChildren> {
        let class = value_class_descriptor(group).unwrap_or_default();
        let missing = |reason: &str, child: &DexValue| {
            FenestraError::new(format!(
                "{reason}\ngroup: {group}\nchild: {child}\nnext missing primitive: {class}.onLayout"
            ))
        };
        self.view_group_child_snapshot(group)
            .iter()
            .map(|child| {
                let view_id = self
                    .view_id_from_value(child)
                    .ok_or_else(|| missing("a child placed by the app has no id", child))?;
                let is_measured_exactly = ["oldWidthMeasureSpec", "oldHeightMeasureSpec"]
                    .into_iter()
                    .all(|name| {
                        matches!(
                            self.read_stored_instance_field(child, &view_old_measure_spec_field(name)),
                            Some(DexValue::Int(spec)) if measure_spec_is_exactly(spec)
                        )
                    });
                if !is_measured_exactly && !self.is_gone(child) {
                    return Err(missing("the app let a child choose its own size", child));
                }
                let bounds = ["left", "top", "right", "bottom"]
                    .map(|side| self.read_view_bound(child, side));
                Ok((view_id, bounds))
            })
            .collect()
    }

    fn is_gone(&self, view: &DexValue) -> bool {
        const GONE: i32 = 8;
        matches!(
            self.read_stored_instance_field(view, &view_visibility_field()),
            Some(DexValue::Int(GONE))
        )
    }
}
