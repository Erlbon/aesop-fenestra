use crate::framework::prelude::*;
use crate::layout_render::{measure_adapter_row, LayoutTheme};
use crate::theme::LayoutThemeStyle;

const UNSPECIFIED_MEASURE_SPEC: i32 = 0;

impl dyn FrameworkVm + '_ {
    // cite: androidx RecyclerView.java#onMeasure, onLayout
    pub(crate) fn lay_out_list(
        &self,
        list: &DexValue,
        parent: Option<&DexValue>,
        window: (i32, i32),
        depth: usize,
    ) -> Result<bool> {
        let geometry = self.runtime_view_root_window_geometry(list, window.0, window.1);
        let place = parent.and_then(|parent| self.projected_view_place(parent, list));
        let Some(Some([left, top, right, bottom])) = place else {
            // cite: frameworks-base LinearLayout.java#measureVertical, mTotalLength, useExcessSpace
            let waits_for_its_place = place.is_some()
                && [geometry.width_spec, geometry.height_spec].contains(&exact_measure_spec(0));
            if waits_for_its_place {
                return Ok(false);
            }
            self.dispatch_runtime_view_frame(
                list,
                geometry.width_spec,
                geometry.height_spec,
                depth,
            )?;
            return Ok(true);
        };

        let (parent_x, parent_y) = parent
            .and_then(|parent| self.view_location_on_screen(parent))
            .unwrap_or_default();
        // cite: frameworks-base ViewGroup.java#getChildMeasureSpec
        // cite: frameworks-base ScrollView.java#measureChild
        let width_spec = if measure_spec_is_exactly(geometry.width_spec) {
            exact_measure_spec(right - left)
        } else {
            at_most_measure_spec((window.0 - parent_x - left).max(0))
        };
        let height_spec = if measure_spec_is_exactly(geometry.height_spec) {
            exact_measure_spec(bottom - top)
        } else if self.is_in_vertical_scroll(list) {
            UNSPECIFIED_MEASURE_SPEC
        } else {
            at_most_measure_spec((window.1 - parent_y - top).max(0))
        };
        self.measure_view(list, width_spec, height_spec, depth)?;
        let measured = |getter: &str| self.view_measured_dimension_or(list, getter, 0);
        let bounds = [
            left,
            top,
            left + measured("getMeasuredWidth"),
            top + measured("getMeasuredHeight"),
        ];
        self.lay_out_view(list, bounds, depth)?;
        Ok(true)
    }

    fn is_in_vertical_scroll(&self, view: &DexValue) -> bool {
        self.view_ancestors(view).iter().any(|ancestor| {
            [
                "Landroid/widget/ScrollView;",
                "Landroidx/core/widget/NestedScrollView;",
            ]
            .into_iter()
            .any(|class| self.value_matches_type(ancestor, class))
        })
    }

    // cite: androidx RecyclerView.java#draw, onDraw
    pub(crate) fn draw_list_decorations(&self, list: &DexValue, depth: usize) -> Result<()> {
        let canvas = self.allocate_object("Landroid/graphics/Canvas;".to_owned());
        for method in ["onDraw", "draw"] {
            self.execute_optional_view_void_method(
                list,
                method,
                vec!["Landroid/graphics/Canvas;".to_owned()],
                vec![list.clone(), canvas.clone()],
                depth,
            )?;
        }
        Ok(())
    }

    // cite: frameworks-base View.java#getX, getY, getTranslationX, getTranslationY
    pub(crate) fn place_in_list(&self, row: &DexValue) -> [i32; 4] {
        let translation =
            |name: &str| match self.read_stored_instance_field(row, &view_float_field(name)) {
                Some(DexValue::Float(value)) => value.round() as i32,
                _ => 0,
            };
        let (x, y) = (translation("translationX"), translation("translationY"));
        [
            self.read_view_bound(row, "left") + x,
            self.read_view_bound(row, "top") + y,
            self.read_view_bound(row, "right") + x,
            self.read_view_bound(row, "bottom") + y,
        ]
    }

    // cite: frameworks-base ViewRootImpl.java#processPointerEvent
    // cite: frameworks-base ViewGroup.java#dispatchTouchEvent, isTransformedTouchPointInView
    pub(crate) fn layout_touch_root(&self, x: f32, y: f32) -> Option<(DexValue, (i32, i32))> {
        let start = self
            .framework()
            .app
            .borrow()
            .activity_stack
            .last()
            .map_or(0, |activity| activity.layout_managed_view_start);
        let managed = self.framework().view.borrow().layout_managed_views.clone();
        managed
            .iter()
            .skip(start)
            .rev()
            .filter_map(runtime_view_root_value)
            .filter(|view| {
                !self.is_nested_in_layout_managed_view(view) && self.view_value_is_shown(view)
            })
            .find_map(|view| {
                let (left, top) = self.view_location_on_screen(&view)?;
                let size = |start, end| {
                    (self.read_view_bound(&view, end) - self.read_view_bound(&view, start)) as f32
                };
                let (x, y) = (x - left as f32, y - top as f32);
                let is_inside =
                    x >= 0.0 && y >= 0.0 && x < size("left", "right") && y < size("top", "bottom");
                is_inside.then_some((view, (left, top)))
            })
    }

    // cite: frameworks-base View.java#requestLayout, mParent
    pub(crate) fn request_layout_of_list_around(&self, view: &DexValue) {
        let ancestors = self.view_ancestors(view);
        let is_in_plain_layout = ancestors.last().is_some_and(is_decor_view)
            && !ancestors.iter().any(|view| self.is_layout_managed(view));
        if ancestors.is_empty() || is_in_plain_layout {
            return;
        }
        self.framework()
            .view
            .borrow_mut()
            .request_layout_traversal();
        for ancestor in ancestors {
            self.write_stored_instance_field(
                &ancestor,
                &view_layout_requested_field(),
                DexValue::Int(1),
            );
            self.framework()
                .view
                .borrow_mut()
                .view_measure_caches
                .remove(&map_identity_key(&ancestor));
            if self.is_layout_managed(&ancestor) {
                return;
            }
        }
    }

    // cite: frameworks-base View.java#performClick
    pub(crate) fn take_row_click_ids(&self, adapter_view_id: i32) -> HashMap<String, i32> {
        let mut state = self.framework().view.borrow_mut();
        let click_ids: Vec<i32> = state
            .adapter_rows
            .get(&adapter_view_id)
            .into_iter()
            .flat_map(|existing| &existing.rows)
            .flat_map(|row| row.click_targets.values().copied().chain([row.click_id]))
            .collect();
        click_ids
            .into_iter()
            .filter_map(|click_id| {
                let view = state.dynamic_view_click_targets.remove(&click_id)?;
                Some((map_identity_key(&view), click_id))
            })
            .collect()
    }

    // cite: frameworks-base View.java#setOnClickListener, performClick
    pub(crate) fn register_clicks_inside_row(
        &self,
        row: &DexValue,
        previous_click_ids: &HashMap<String, i32>,
    ) -> BTreeMap<i32, i32> {
        let row_key = map_identity_key(row);
        let inner_views: Vec<(i32, DexValue)> = self
            .framework()
            .view
            .borrow()
            .inflated_view_children
            .iter()
            .filter(|((parent_key, _), _)| *parent_key == row_key)
            .map(|((_, view_id), view)| (*view_id, view.clone()))
            .collect();
        inner_views
            .into_iter()
            .filter(|(_, view)| view != row && self.view_takes_presses(view))
            .map(|(view_id, view)| {
                let click_id = self.row_click_id(&view, previous_click_ids);
                let mut state = self.framework().view.borrow_mut();
                state.dynamic_view_click_targets.insert(click_id, view);
                (view_id, click_id)
            })
            .collect()
    }

    // cite: frameworks-base View.java#performClick
    pub(crate) fn row_click_id(
        &self,
        view: &DexValue,
        previous_click_ids: &HashMap<String, i32>,
    ) -> i32 {
        let previous = previous_click_ids.get(&map_identity_key(view)).copied();
        previous.unwrap_or_else(|| {
            let mut state = self.framework().view.borrow_mut();
            state.allocate_adapter_item_click_id()
        })
    }

    // cite: frameworks-base View.java#measure, onMeasure
    pub(crate) fn measure_list_row(
        &self,
        row: &DexValue,
        width_spec: i32,
        height_spec: i32,
    ) -> Result<Option<(i32, i32)>> {
        let Some(layout_id) = self.row_view_layout_id(row) else {
            return Ok(None);
        };
        if !self.is_nested_in_layout_managed_view(row) {
            return Ok(None);
        }
        let Some(apk) = self.cached_apk() else {
            return Ok(None);
        };
        let activity = self
            .framework()
            .app
            .borrow()
            .activity_stack
            .last()
            .map(|activity| activity.receiver.clone());
        let Some(activity) = activity else {
            return Ok(None);
        };
        let theme = LayoutTheme {
            styles: self
                .context_theme_style_snapshot(&activity)
                .into_iter()
                .map(|style| LayoutThemeStyle {
                    resource_id: style.resource_id,
                    force: style.force,
                })
                .collect(),
            config: self.resource_resolution_config(),
        };
        let content = self.capture_adapter_row(row, layout_id);
        let size = measure_adapter_row(apk, &theme, &content, width_spec, height_spec)?;
        Ok(size.map(|(width, height)| (width as i32, height as i32)))
    }
}
