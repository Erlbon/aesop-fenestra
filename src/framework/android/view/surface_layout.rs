use crate::framework::android::app::impls::layout_root_id_from_identity_key;
use crate::framework::prelude::*;

const MATCH_PARENT: i32 = -1;
const WRAP_CONTENT: i32 = -2;

struct ChildParams {
    width: i32,
    height: i32,
    gravity: i32,
    margins: [i32; 4],
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base ViewRootImpl.java#performLayout
    // cite: frameworks-base SurfaceView.java#setFrame, updateSurface
    pub(crate) fn lay_out_surface_views(
        &self,
        width: i32,
        height: i32,
        depth: usize,
    ) -> Result<()> {
        let views: Vec<DexValue> = {
            let gles = self.framework().gles.borrow();
            gles.surface_holders
                .iter()
                .filter(|(key, _)| !gles.gl_surface_views.contains_key(*key))
                .map(|(_, holder)| holder.view.clone())
                .collect()
        };
        for view in views {
            let Some(path) = self.path_from_content_layout(&view) else {
                continue;
            };
            self.write_view_bounds(&path[0], 0, 0, width, height);
            for pair in path.windows(2) {
                if !self.lay_out_frame_layout_child(&pair[0], &pair[1], depth)? {
                    break;
                }
            }
        }
        Ok(())
    }

    fn path_from_content_layout(&self, view: &DexValue) -> Option<Vec<DexValue>> {
        let content_layouts = {
            let app = self.framework().app.borrow();
            let start = app.activity_stack.last()?.content_layout_start;
            app.content_layouts.get(start..)?.to_vec()
        };
        let state = self.framework().view.borrow();
        let mut path = vec![view.clone()];
        while path.len() <= MAX_INVOCATION_DEPTH {
            let key = map_identity_key(path.last()?);
            if layout_root_id_from_identity_key(&key)
                .is_some_and(|layout_id| content_layouts.contains(&layout_id))
            {
                path.reverse();
                return Some(path);
            }
            path.push(state.view_parents.get(&key)?.clone());
        }
        None
    }

    // cite: frameworks-base FrameLayout.java#onMeasure, layoutChildren, DEFAULT_CHILD_GRAVITY
    // cite: frameworks-base ViewGroup.java#measureChildWithMargins, getChildMeasureSpec
    fn lay_out_frame_layout_child(
        &self,
        parent: &DexValue,
        child: &DexValue,
        depth: usize,
    ) -> Result<bool> {
        const CENTER_HORIZONTAL: i32 = 1;
        const RIGHT: i32 = 5;
        const CENTER_VERTICAL: i32 = 0x10;
        const BOTTOM: i32 = 0x50;
        let params = self.child_params(child);
        if !self.lays_out_like_frame_layout(parent)?
            || (self.value_matches_type(child, "Landroid/view/ViewGroup;")
                && [params.width, params.height].contains(&WRAP_CONTENT))
        {
            let class = value_class_descriptor(parent).unwrap_or_default();
            let error = FenestraError::new(format!(
                "a surface view was not laid out\nparent: {parent}\nchild: {child}\nnext missing primitive: {class}.onLayout around a SurfaceView"
            ));
            if crate::missing::strict_enabled() {
                return Err(error);
            }
            crate::missing::record_from_error_message(&error.to_string());
            return Ok(false);
        }
        let padding = ["paddingLeft", "paddingTop", "paddingRight", "paddingBottom"].map(|name| {
            match self.read_stored_instance_field(parent, &view_padding_field(name)) {
                Some(DexValue::Int(value)) => value,
                _ => 0,
            }
        });
        let [left, top, right, bottom] = params.margins;
        let parent_size =
            |start, end| self.read_view_bound(parent, end) - self.read_view_bound(parent, start);
        let inner_width = parent_size("left", "right") - padding[0] - padding[2];
        let inner_height = parent_size("top", "bottom") - padding[1] - padding[3];
        self.measure_view(
            child,
            root_measure_spec((inner_width - left - right).max(0), params.width),
            root_measure_spec((inner_height - top - bottom).max(0), params.height),
            depth,
        )?;
        let width = self.view_measured_dimension_or(child, "getMeasuredWidth", inner_width);
        let height = self.view_measured_dimension_or(child, "getMeasuredHeight", inner_height);
        let x = padding[0]
            + match params.gravity & 0x07 {
                CENTER_HORIZONTAL => (inner_width - width) / 2 + left - right,
                RIGHT => inner_width - width - right,
                _ => left,
            };
        let y = padding[1]
            + match params.gravity & 0x70 {
                CENTER_VERTICAL => (inner_height - height) / 2 + top - bottom,
                BOTTOM => inner_height - height - bottom,
                _ => top,
            };
        self.write_view_bounds(child, x, y, x + width, y + height);
        Ok(true)
    }

    fn lays_out_like_frame_layout(&self, view: &DexValue) -> Result<bool> {
        let class = value_class_descriptor(view).unwrap_or_default();
        if !self.descriptor_matches_type(class, "Landroid/widget/FrameLayout;") {
            return Ok(false);
        }
        let on_layout = DexMethodId {
            class_descriptor: class.to_owned(),
            name: "onLayout".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VZIIII".to_owned(),
                return_type: "V".to_owned(),
                parameters: ["Z", "I", "I", "I", "I"].map(str::to_owned).to_vec(),
            },
        };
        Ok(self
            .resolve_exact_method_in_class_hierarchy(class, &on_layout)?
            .is_none())
    }

    // cite: frameworks-base FrameLayout.java#generateDefaultLayoutParams, LayoutParams, UNSPECIFIED_GRAVITY
    fn child_params(&self, child: &DexValue) -> ChildParams {
        const TOP_START: i32 = 0x0080_0033;
        let params = self.read_stored_instance_field(child, &view_layout_params_field());
        let int = |field: DexFieldId, default: i32| match params
            .as_ref()
            .and_then(|params| self.read_stored_instance_field(params, &field))
        {
            Some(DexValue::Int(value)) => value,
            _ => default,
        };
        let gravity = int(frame_layout_params_gravity_field(), -1);
        ChildParams {
            width: int(view_group_layout_params_int_field("width"), MATCH_PARENT),
            height: int(view_group_layout_params_int_field("height"), MATCH_PARENT),
            gravity: if gravity == -1 { TOP_START } else { gravity },
            margins: ["leftMargin", "topMargin", "rightMargin", "bottomMargin"]
                .map(|name| int(view_group_margin_layout_params_int_field(name), 0)),
        }
    }
}
