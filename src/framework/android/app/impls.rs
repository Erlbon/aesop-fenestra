use crate::framework::android::view::impls::helpers::adapter_view_selected_position_field;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::env;

use crate::framework::android::app::activity::activity_flag_field;
use crate::framework::android::content::res::impls::bitmap_drawable_resource_id_field;
use crate::framework::android::view::impls::helpers::layout_id_from_reference_str;
use crate::framework::prelude::*;
use crate::window_manager::{self, WindowRegistration};

macro_rules! rt_int_field {
    ($rt:expr, $obj:expr, $field:expr $(,)?) => {{
        match $rt.read_stored_instance_field($obj, $field) {
            Some(DexValue::Int(value)) => Some(value),
            _ => None,
        }
    }};
}

macro_rules! rt_float_field {
    ($rt:expr, $obj:expr, $field:expr $(,)?) => {{
        match $rt.read_stored_instance_field($obj, $field) {
            Some(DexValue::Float(value)) => Some(value),
            _ => None,
        }
    }};
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn view_snapshot(&self) -> DexViewSnapshot {
        let active_activity = self.framework().app.borrow().activity_stack.last().cloned();
        let content_layout_start = active_activity
            .as_ref()
            .map(|activity| activity.content_layout_start)
            .unwrap_or(0);
        let view_lookup_start = active_activity
            .as_ref()
            .map(|activity| activity.view_lookup_start)
            .unwrap_or(0);
        let runtime_view_root_start = active_activity
            .as_ref()
            .map(|activity| activity.runtime_view_root_start)
            .unwrap_or(0);
        let theme_styles = active_activity
            .as_ref()
            .map(|activity| self.context_theme_style_snapshot(&activity.receiver))
            .unwrap_or_default();
        let focused_view_key = self
            .framework()
            .view
            .borrow()
            .focused_view
            .as_ref()
            .map(map_identity_key);

        let content_layouts =
            self.framework().app.borrow().content_layouts[content_layout_start..].to_vec();
        let inflated_layouts = self.attached_inflated_layout_ids();
        let dynamic_children = self.dynamic_container_children_snapshot();
        let container_layouts =
            self.container_layouts_snapshot(&content_layouts, &inflated_layouts);
        let view_field_snapshot =
            view_field_snapshot(self, focused_view_key.as_deref(), &content_layouts);
        let display_size = self.display_size();
        let windows = {
            let mut window_state = self.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            window_state.prune_expired_toasts(self.current_monotonic_time_nanos());
            window_state.snapshot_windows()
        };
        let view_state = self.framework().view.borrow();
        let app_state = self.framework().app.borrow();

        DexViewSnapshot {
            content_layouts,
            inflated_layouts,
            theme_styles,
            resource_sdk_version: BOOTSTRAP_ANDROID_SDK_INT as u16,
            resource_ui_mode: self.current_configuration_ui_mode(),
            resource_display_width: display_size.width() as u16,
            resource_display_height: display_size.height() as u16,
            runtime_view_roots: view_state.runtime_view_roots[runtime_view_root_start..].to_vec(),
            runtime_canvas_frames: runtime_canvas_frame_snapshot(self),
            view_lookup_ids: view_state.view_lookup_ids[view_lookup_start..].to_vec(),
            view_texts: view_field_snapshot.texts,
            view_text_cursors: view_field_snapshot.cursors,
            view_images: view_field_snapshot.images,
            view_visibilities: view_field_snapshot.visibilities,
            transparent_view_ids: view_field_snapshot.transparent_view_ids,
            view_enabled_states: view_field_snapshot.enabled_states,
            click_listeners: click_listener_snapshot(&view_state.view_click_listeners),
            declared_on_click_handlers: declared_on_click_snapshot(
                &view_state.view_declared_on_click_handlers,
            ),
            adapter_rows: adapter_rows_snapshot(&view_state.adapter_rows),
            dynamic_children,
            container_layouts,
            activity_overlays: activity_overlays_snapshot(&app_state),
            dialog_overlays: dialog_overlays_snapshot(self, &app_state, &view_state),
            windows,
            action_bar_title: app_state.action_bar_title.clone(),
            action_bar_nav_icon: app_state
                .action_bar_nav_icon
                .and_then(|id| u32::try_from(id).ok()),
            action_bar_overflow_open: app_state.action_bar_overflow_open,
            action_bar_present: app_state.action_bar_present,
            action_bar_home_as_up: app_state.action_bar_home_as_up,
            options_menu: options_menu_snapshot(&app_state.options_menu),
        }
    }

    pub(crate) fn activity_overlays(&self) -> Vec<DexActivityOverlay> {
        activity_overlays_snapshot(&self.framework().app.borrow())
    }

    pub(crate) fn dialog_overlays(&self) -> Vec<DexDialogOverlay> {
        let app = self.framework().app.borrow();
        let view = self.framework().view.borrow();
        dialog_overlays_snapshot(self, &app, &view)
    }

    pub(crate) fn dialog_content_layouts(&self) -> Vec<i32> {
        let runtime = self.framework().app.borrow();
        let dialog_content_layout_start = runtime
            .activity_stack
            .last()
            .map(|activity| activity.dialog_content_layout_start)
            .unwrap_or(0);

        runtime.dialog_content_layouts[dialog_content_layout_start..].to_vec()
    }

    pub(crate) fn preference_snapshot(&self) -> Result<Vec<DexPreferenceSnapshot>> {
        let inflated = self.inflated_preference_snapshot();
        if !inflated.is_empty() {
            return Ok(inflated);
        }

        let (min_object_id, excluded_ranges) = self.active_object_scope();
        preference_snapshot_from_runtime(self, self, min_object_id, &excluded_ranges, 0)
    }

    pub(crate) fn has_preference_groups(&self) -> bool {
        let (min_object_id, excluded_ranges) = self.active_object_scope();
        !self.inflated_preference_snapshot().is_empty()
            || !preference_group_lists(self, min_object_id, &excluded_ranges).is_empty()
    }

    fn active_object_scope(&self) -> (u64, Vec<(u64, u64)>) {
        let app = self.framework().app.borrow();
        let min_object_id = app
            .activity_stack
            .last()
            .map_or(0, |activity| activity.object_start);
        (min_object_id, app.finished_object_ranges.clone())
    }

    pub(crate) fn perform_preference_click(
        &self,
        preference_key: &str,
        depth: usize,
    ) -> Result<i32> {
        let preference = self
            .preference_value(preference_key, depth)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "preference click target was not found\npreference key: {preference_key}"
                ))
            })?;
        let Some(class_descriptor) = value_class_descriptor(&preference).map(str::to_owned) else {
            return Err(FenestraError::new(format!(
                "preference click target has no class descriptor\npreference key: {preference_key}"
            )));
        };
        let perform_click_method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "performClick".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "V".to_owned(),
                return_type: "V".to_owned(),
                parameters: Vec::new(),
            },
        };
        let dialog_count = self.framework().app.borrow().active_dialog_overlays.len();
        // cite: androidx Preference.java#mClickListener, performClick
        let result = if let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &perform_click_method)?
        {
            self.execute_method(None, &resolved, Some(&[preference]), depth + 1)?
        } else if let Some(listener) = preference_click_listener(self, preference_key) {
            let Some(listener_class) = value_class_descriptor(&listener).map(str::to_owned) else {
                return Err(FenestraError::new(format!(
                    "Preference click listener has no class descriptor\npreference key: {preference_key}"
                )));
            };
            let on_click_method = DexMethodId {
                class_descriptor: listener_class.clone(),
                name: "onClick".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "VL".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec!["Landroid/view/View;".to_owned()],
                },
            };
            let Some(resolved) =
                self.resolve_exact_method_in_class_hierarchy(&listener_class, &on_click_method)?
            else {
                return Err(FenestraError::new(format!(
                    "Preference click listener onClick was not found\nclass: {listener_class}\nnext missing primitive: AndroidX Preference click dispatch"
                )));
            };
            let synthetic_view = self.allocate_object("Landroid/view/View;".to_owned());
            self.execute_method(
                None,
                &resolved,
                Some(&[listener, synthetic_view]),
                depth + 1,
            )?
        } else {
            return Err(FenestraError::new(format!(
                "Preference click method was not found\nclass: {class_descriptor}\nnext missing primitive: AndroidX Preference click dispatch"
            )));
        };

        match result {
            DexExecutionResult::Void => {
                self.show_list_preference_dialog_if_needed(
                    preference_key,
                    &class_descriptor,
                    dialog_count,
                )?;
                self.show_edit_text_preference_dialog_if_needed(
                    preference_key,
                    &class_descriptor,
                    dialog_count,
                )?;

                Ok(1)
            }
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => Err(FenestraError::new(
                "Preference click method did not complete normally",
            )),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "Preference click method did not complete normally",
                ))
            }
        }
    }

    fn preference_value(&self, preference_key: &str, depth: usize) -> Result<Option<DexValue>> {
        let (min_object_id, excluded_ranges) = {
            let app = self.framework().app.borrow();
            let min_id = app
                .activity_stack
                .last()
                .map(|activity| activity.object_start)
                .unwrap_or(0);
            (min_id, app.finished_object_ranges.clone())
        };
        let group_children =
            preference_group_children(self, min_object_id, &excluded_ranges, depth)?;

        for children in group_children.values() {
            for child in children {
                if map_identity_key(child) == preference_key {
                    return Ok(Some(child.clone()));
                }
            }
        }

        Ok(None)
    }

    fn show_list_preference_dialog_if_needed(
        &self,
        preference_key: &str,
        class_descriptor: &str,
        dialog_count_before_click: usize,
    ) -> Result<()> {
        if !self.descriptor_matches_type(class_descriptor, "Landroidx/preference/ListPreference;")
            && !self.descriptor_matches_type(
                class_descriptor,
                "Landroid/support/v7/preference/ListPreference;",
            )
        {
            return Ok(());
        }
        if self.framework().app.borrow().active_dialog_overlays.len() != dialog_count_before_click {
            return Ok(());
        }

        let (title, entries, entry_values, current_value) = {
            let title = preference_title_and_summary(self, preference_key).map(|(title, _)| title);
            let (entries, entry_values, current_value) =
                list_preference_entries_and_values(self, preference_key);

            (title, entries, entry_values, current_value)
        };

        if entries.is_empty() {
            return Err(FenestraError::new(format!(
                "ListPreference click reached no entries\npreference key: {preference_key}\nclass: {class_descriptor}\nnext missing primitive: Android ListPreference entries"
            )));
        }
        if entries.len() != entry_values.len() {
            return Err(FenestraError::new(format!(
                "ListPreference entry and value arrays have different lengths\npreference key: {preference_key}\nentries: {}\nentry values: {}\nnext missing primitive: Android ListPreference entryValues",
                entries.len(),
                entry_values.len()
            )));
        }

        let items = entries
            .into_iter()
            .zip(entry_values)
            .map(|(text, value)| RuntimeDialogItem {
                selected: current_value.as_deref() == Some(value.as_str()),
                action: RuntimeDialogItemAction::ListPreferenceValue {
                    preference_key: preference_key.to_owned(),
                    value,
                },
                text,
                enabled: true,
            })
            .collect();

        let mut runtime = self.framework().app.borrow_mut();
        let dialog_key = format!("androidx-preference-list-dialog:{preference_key}");
        runtime
            .active_dialog_overlays
            .retain(|dialog| dialog.dialog_key != dialog_key);
        runtime.active_dialog_overlays.push(RuntimeDialogOverlay {
            dialog_key,
            title,
            content_layouts: Vec::new(),
            items,
            buttons: Vec::new(),
            input_value: None,
        });

        Ok(())
    }

    fn show_edit_text_preference_dialog_if_needed(
        &self,
        preference_key: &str,
        class_descriptor: &str,
        dialog_count_before_click: usize,
    ) -> Result<()> {
        if !self
            .descriptor_matches_type(class_descriptor, "Landroidx/preference/EditTextPreference;")
            && !self.descriptor_matches_type(
                class_descriptor,
                "Landroid/support/v7/preference/EditTextPreference;",
            )
        {
            return Ok(());
        }
        if self.framework().app.borrow().active_dialog_overlays.len() != dialog_count_before_click {
            return Ok(());
        }

        let (title, current_value) = {
            let title = preference_title_and_summary(self, preference_key).map(|(title, _)| title);
            let current_value = edit_text_preference_text(self, preference_key);

            (title, current_value)
        };

        let mut runtime = self.framework().app.borrow_mut();
        let dialog_key = format!("androidx-preference-edit-dialog:{preference_key}");
        runtime
            .active_dialog_overlays
            .retain(|dialog| dialog.dialog_key != dialog_key);
        runtime.active_dialog_overlays.push(RuntimeDialogOverlay {
            dialog_key,
            title,
            content_layouts: Vec::new(),
            items: Vec::new(),
            buttons: vec![
                RuntimeDialogButton {
                    text: "Cancel".to_owned(),
                    enabled: true,
                    action: RuntimeDialogButtonAction::Dismiss,
                },
                RuntimeDialogButton {
                    text: "OK".to_owned(),
                    enabled: true,
                    action: RuntimeDialogButtonAction::CommitEditTextPreference {
                        preference_key: preference_key.to_owned(),
                    },
                },
            ],
            input_value: Some(current_value.unwrap_or_default()),
        });

        Ok(())
    }

    pub(crate) fn edit_active_dialog_input(
        &self,
        characters: &str,
        key: crate::input::InputKey,
    ) -> i32 {
        let mut runtime = self.framework().app.borrow_mut();
        let Some(dialog) = runtime
            .active_dialog_overlays
            .iter_mut()
            .rev()
            .find(|dialog| dialog.input_value.is_some())
        else {
            return 0;
        };
        let Some(value) = dialog.input_value.as_mut() else {
            return 0;
        };

        if key == crate::input::InputKey::DeleteBackward {
            value.pop();
            return 1;
        }

        let printable = characters
            .chars()
            .filter(|character| !character.is_control())
            .collect::<String>();
        if printable.is_empty() {
            return 0;
        }
        value.push_str(&printable);

        1
    }

    fn set_edit_text_preference_value(
        &self,
        preference_key: &str,
        value: &str,
        depth: usize,
    ) -> Result<()> {
        let preference = self
            .preference_value(preference_key, depth)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                "EditTextPreference commit target was not found\npreference key: {preference_key}"
            ))
            })?;
        let Some(class_descriptor) = value_class_descriptor(&preference) else {
            return Err(FenestraError::new(format!(
                "EditTextPreference commit target has no class descriptor\npreference key: {preference_key}"
            )));
        };

        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "setText".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Ljava/lang/String;".to_owned()],
            },
        };
        let resolved = self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?;
        let Some(resolved) = resolved else {
            return Err(FenestraError::new(format!(
                "EditTextPreference setText was not found\nclass: {class_descriptor}\nnext missing primitive: AndroidX EditTextPreference text commit"
            )));
        };
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[
                preference,
                DexValue::String(std::rc::Rc::from(value.to_owned())),
            ]),
            depth + 1,
        )?;

        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => Err(FenestraError::new(
                "EditTextPreference setText did not complete normally",
            )),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "EditTextPreference setText did not complete normally",
                ))
            }
        }
    }

    fn set_list_preference_value(
        &self,
        preference_key: &str,
        value: &str,
        depth: usize,
    ) -> Result<()> {
        let preference = self
            .preference_value(preference_key, depth)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                "ListPreference selection target was not found\npreference key: {preference_key}"
            ))
            })?;
        let Some(class_descriptor) = value_class_descriptor(&preference) else {
            return Err(FenestraError::new(format!(
                "ListPreference selection target has no class descriptor\npreference key: {preference_key}"
            )));
        };
        if !self.descriptor_matches_type(class_descriptor, "Landroidx/preference/ListPreference;")
            && !self.descriptor_matches_type(
                class_descriptor,
                "Landroid/support/v7/preference/ListPreference;",
            )
        {
            return Err(FenestraError::new(format!(
                "dialog item target is not a ListPreference\npreference key: {preference_key}\nclass: {class_descriptor}"
            )));
        }

        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "setValue".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Ljava/lang/String;".to_owned()],
            },
        };
        let resolved = self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?;
        let Some(resolved) = resolved else {
            return Err(FenestraError::new(format!(
                "ListPreference value setter was not found\npreference key: {preference_key}\nclass: {class_descriptor}\nnext missing primitive: AndroidX ListPreference value commit"
            )));
        };
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[
                preference,
                DexValue::String(std::rc::Rc::from(value.to_owned())),
            ]),
            depth + 1,
        )?;

        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => Err(FenestraError::new(
                "ListPreference value setter did not complete normally",
            )),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "ListPreference value setter did not complete normally",
                ))
            }
        }
    }

    pub(crate) fn active_activity_start(&self) -> Option<RuntimeActivityStart> {
        self.framework()
            .app
            .borrow()
            .activity_stack
            .last()
            .map(|activity| RuntimeActivityStart {
                class_descriptor: activity.class_descriptor.clone(),
                method_signature: activity.method_signature.clone(),
                result: activity.result.clone(),
            })
    }

    pub(crate) fn start_activity_on_create(
        &self,
        class_descriptor: &str,
        depth: usize,
    ) -> Result<RuntimeActivityStart> {
        self.post_main_thread_activity_task(ActivityTask::Launch(ActivityLaunch {
            class_descriptor: class_descriptor.to_owned(),
            ..ActivityLaunch::default()
        }));
        let display_size = self.display_size();
        self.dispatch_pending_main_loop(display_size.width(), display_size.height(), depth)?;

        self.active_activity_start().ok_or_else(|| {
            FenestraError::new(format!(
                "Activity launch did not produce an active Activity start record\nactivity: {class_descriptor}\nnext missing primitive: ActivityThread launch dispatch"
            ))
        })
    }

    // cite: frameworks-base ActivityThread.java#handleLaunchActivity
    // cite: frameworks-base TaskFragment.java#resumeTopActivity, startPausing
    fn dispatch_activity_launch(&self, launch: ActivityLaunch, depth: usize) -> Result<()> {
        let ActivityLaunch {
            class_descriptor,
            intent: launch_intent,
            result_target,
            results,
            saved_state,
        } = launch;
        let resumed = self
            .framework()
            .app
            .borrow()
            .activity_records
            .iter()
            .find(|record| record.state == FragmentState::Resumed)
            .map(|record| record.activity.clone());
        if let Some(resumed) = resumed {
            self.dispatch_user_leaving(&resumed, launch_intent.as_ref(), depth + 1)?;
            self.lower_activity_state(&resumed, FragmentState::Started, depth + 1)?;
        }

        {
            let mut app = self.framework().app.borrow_mut();
            let chrome = crate::framework::state::SavedActivityChrome {
                action_bar_title: app.action_bar_title.take(),
                action_bar_nav_icon: app.action_bar_nav_icon.take(),
                action_bar_nav_click: app.action_bar_nav_click.take(),
                action_bar_present: std::mem::take(&mut app.action_bar_present),
                action_bar_home_as_up: std::mem::take(&mut app.action_bar_home_as_up),
                options_menu: std::mem::take(&mut app.options_menu),
                inflated_preferences: std::mem::take(&mut app.inflated_preferences),
            };
            if let Some(active) = app.activity_stack.last_mut() {
                active.saved_chrome = Some(chrome);
            }
            app.action_bar_overflow_open = false;
        }
        {
            let _span = trace::span("runtime", "ensure Application initialized");
            self.ensure_application_initialized(depth)?;
        }

        let resolved = {
            let _span = trace::span("runtime", "resolve Activity.onCreate");
            self.resolve_named_method(&class_descriptor, "onCreate")?
        };
        let mut initial_arguments = {
            let _span = trace::span("runtime", "prepare Activity.onCreate arguments");
            self.prepare_entrypoint_initial_arguments(&resolved)?
        };
        let create_state = saved_state.clone().unwrap_or(DexValue::Null);
        if let Some([_, state, ..]) = initial_arguments.as_deref_mut() {
            *state = create_state.clone();
        }
        let activity_receiver = activity_receiver_argument(&initial_arguments)?;
        let method_signature = resolved.method.display_signature();

        self.push_activity(
            resolved.class_descriptor.clone(),
            activity_receiver.clone(),
            method_signature.clone(),
        );
        if let Some(active) = self.framework().app.borrow_mut().activity_stack.last_mut() {
            active.result_target = result_target;
        }
        self.with_activity_record(&activity_receiver, |record| {
            record.results = results;
            record.saved_state = saved_state.clone();
        });
        // cite: frameworks-base Activity.java#attach, mIntent, mWindow
        let resolved_intent = launch_intent.unwrap_or_else(|| {
            let intent = self.allocate_object("Landroid/content/Intent;".to_owned());
            let pkg = self.bootstrap_process_name();
            let class_name = resolved
                .class_descriptor
                .strip_prefix('L')
                .and_then(|s| s.strip_suffix(';'))
                .unwrap_or(&resolved.class_descriptor)
                .replace('/', ".");
            let component = crate::framework::android::content::intent::allocate_component_name(
                self,
                &pkg,
                &class_name,
            );
            let _ = self.write_stored_instance_field(
                &intent,
                &crate::framework::android::content::intent::intent_component_field(),
                component,
            );
            intent
        });
        let _ = self.write_stored_instance_field(
            &activity_receiver,
            &DexFieldId {
                class_descriptor: "Landroid/app/Activity;".to_owned(),
                name: "mIntent".to_owned(),
                type_descriptor: "Landroid/content/Intent;".to_owned(),
            },
            resolved_intent,
        );
        self.ensure_activity_window_attached(&activity_receiver);
        self.apply_manifest_activity_theme(&resolved.class_descriptor, &activity_receiver);
        let result = {
            let _span = trace::span("runtime", "execute Activity.onCreate method");
            self.execute_method(None, &resolved, initial_arguments.as_deref(), depth)?
        };

        match result {
            DexExecutionResult::Void => {}
            DexExecutionResult::Parked(ref execution) => {
                self.complete_parked_current_thread(execution.clone(), depth)?;
            }
            result => {
                return Err(FenestraError::new(format!(
                    "Activity onCreate returned a value\nclass: {}\nmethod: {}\nresult: {}",
                    resolved.class_descriptor, method_signature, result
                )));
            }
        }

        {
            let _span = trace::span("runtime", "dispatch onActivityCreated callbacks");
            self.dispatch_activity_lifecycle_callbacks(
                &activity_receiver,
                "onActivityCreated",
                Some(create_state.clone()),
                depth + 1,
            )?;
        }
        // cite: frameworks-base Activity.java#performCreate
        {
            let _span = trace::span(
                "runtime",
                "dispatch FragmentManager.dispatchActivityCreated",
            );
            self.dispatch_activity_fragments_state(
                &activity_receiver,
                crate::framework::state::FragmentState::ActivityCreated,
                depth + 1,
            )?;
        }
        {
            let _span = trace::span("runtime", "dispatch onActivityPostCreated callbacks");
            self.dispatch_activity_lifecycle_callbacks(
                &activity_receiver,
                "onActivityPostCreated",
                Some(create_state),
                depth + 1,
            )?;
        }
        self.set_activity_state(&activity_receiver, FragmentState::Created);
        {
            let _span = trace::span("runtime", "dispatch Activity foreground lifecycle");
            let restored_state =
                saved_state.filter(|_| self.activity_is_on_stack(&activity_receiver));
            self.dispatch_activity_start(
                &resolved.class_descriptor,
                &activity_receiver,
                depth + 1,
            )?;
            // cite: frameworks-base ActivityThread.java#shouldRestoreInstanceState, callActivityOnRestoreInstanceState
            if restored_state.is_some() {
                self.dispatch_activity_method(
                    &resolved.class_descriptor,
                    &activity_receiver,
                    "onRestoreInstanceState",
                    restored_state,
                    depth + 1,
                )?;
            }
            self.dispatch_activity_resume(
                &resolved.class_descriptor,
                &activity_receiver,
                depth + 1,
            )?;
        }
        if !self.activity_is_on_stack(&activity_receiver) {
            return Ok(());
        }
        // cite: frameworks-base DecorView.java#onAttachedToWindow
        self.dispatch_optional_activity_lifecycle_callback(
            &resolved.class_descriptor,
            &activity_receiver,
            "onAttachedToWindow",
            depth + 1,
        )?;

        self.auto_focus_default_view()?;

        self.capture_options_menu(&resolved.class_descriptor, &activity_receiver, depth + 1)?;

        self.finish_active_activity(result.to_string());
        self.settle_activity_states(depth + 1)
    }

    // cite: frameworks-base Activity.java#performStart
    // cite: frameworks-base ActivityThread.java#handleStartActivity
    fn dispatch_activity_start(
        &self,
        class_descriptor: &str,
        activity_receiver: &DexValue,
        depth: usize,
    ) -> Result<()> {
        if !self.activity_is_on_stack(activity_receiver) {
            return Ok(());
        }
        let _ = self.exec_pending_activity_fragments(activity_receiver, depth + 1)?;
        self.dispatch_optional_activity_lifecycle_callback(
            class_descriptor,
            activity_receiver,
            "onStart",
            depth + 1,
        )?;
        self.dispatch_activity_lifecycle_callbacks(
            activity_receiver,
            "onActivityStarted",
            None,
            depth + 1,
        )?;
        self.dispatch_activity_fragments_state(
            activity_receiver,
            crate::framework::state::FragmentState::Started,
            depth + 1,
        )?;
        self.dispatch_activity_lifecycle_callbacks(
            activity_receiver,
            "onActivityPostStarted",
            None,
            depth + 1,
        )?;
        self.set_activity_state(activity_receiver, FragmentState::Started);
        Ok(())
    }

    // cite: frameworks-base Activity.java#performResume
    // cite: frameworks-base ActivityThread.java#performResumeActivity
    // cite: frameworks-base ActivityResultItem.java#CALL_ACTIVITY_RESULT_BEFORE_RESUME
    fn dispatch_activity_resume(
        &self,
        class_descriptor: &str,
        activity_receiver: &DexValue,
        depth: usize,
    ) -> Result<()> {
        for result in self.take_activity_results(activity_receiver) {
            self.deliver_activity_result(activity_receiver, result, depth)?;
        }
        if !self.activity_is_on_stack(activity_receiver) {
            return Ok(());
        }
        let _ = self.exec_pending_activity_fragments(activity_receiver, depth + 1)?;
        self.dispatch_optional_activity_lifecycle_callback(
            class_descriptor,
            activity_receiver,
            "onResume",
            depth + 1,
        )?;
        self.dispatch_activity_lifecycle_callbacks(
            activity_receiver,
            "onActivityResumed",
            None,
            depth + 1,
        )?;
        self.dispatch_activity_fragments_state(
            activity_receiver,
            crate::framework::state::FragmentState::Resumed,
            depth + 1,
        )?;
        let _ = self.exec_pending_activity_fragments(activity_receiver, depth + 1)?;
        self.dispatch_optional_activity_lifecycle_callback(
            class_descriptor,
            activity_receiver,
            "onPostResume",
            depth + 1,
        )?;
        self.dispatch_activity_lifecycle_callbacks(
            activity_receiver,
            "onActivityPostResumed",
            None,
            depth + 1,
        )?;
        self.with_activity_record(activity_receiver, |record| {
            record.state = FragmentState::Resumed;
            record.saved_state = None;
        });
        Ok(())
    }

    // cite: frameworks-base Activity.java#performUserLeaving
    // cite: frameworks-base ActivityStarter.java#mUserLeaving, FLAG_ACTIVITY_NO_USER_ACTION
    fn dispatch_user_leaving(
        &self,
        activity: &DexValue,
        launch_intent: Option<&DexValue>,
        depth: usize,
    ) -> Result<()> {
        const FLAG_ACTIVITY_NO_USER_ACTION: i32 = 0x0004_0000;
        let flags = launch_intent.and_then(|intent| {
            self.read_stored_instance_field(
                intent,
                &crate::framework::android::content::intent::intent_flags_field(),
            )
        });
        let denied = matches!(flags, Some(DexValue::Int(flags)) if flags & FLAG_ACTIVITY_NO_USER_ACTION != 0);
        let Some(class_descriptor) = value_class_descriptor(activity).filter(|_| !denied) else {
            return Ok(());
        };
        for method_name in ["onUserInteraction", "onUserLeaveHint"] {
            self.dispatch_optional_activity_lifecycle_callback(
                class_descriptor,
                activity,
                method_name,
                depth,
            )?;
        }
        Ok(())
    }

    // cite: frameworks-base ActivityThread.java#callActivityOnSaveInstanceState
    // cite: frameworks-base Activity.java#performSaveInstanceState
    fn save_activity_state(
        &self,
        class_descriptor: &str,
        activity: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let state = self.allocate_object("Landroid/os/Bundle;".to_owned());
        self.with_activity_record(activity, |record| record.saved_state = Some(state.clone()));
        let notify = |callback| {
            self.dispatch_activity_lifecycle_callbacks(
                activity,
                callback,
                Some(state.clone()),
                depth + 1,
            )
        };
        notify("onActivityPreSaveInstanceState")?;
        self.dispatch_activity_method(
            class_descriptor,
            activity,
            "onSaveInstanceState",
            Some(state.clone()),
            depth + 1,
        )?;
        notify("onActivitySaveInstanceState")?;
        notify("onActivityPostSaveInstanceState")
    }

    // cite: frameworks-base Activity.java#performPause, performStop
    pub(crate) fn stop_active_activity(&self, depth: usize) -> Result<()> {
        let Some(activity) = self.active_activity_receiver() else {
            return Ok(());
        };
        self.lower_activity_state(&activity, FragmentState::Stopped, depth)
    }

    fn with_activity_record<T>(
        &self,
        activity: &DexValue,
        use_record: impl FnOnce(&mut ActivityRecord) -> T,
    ) -> Option<T> {
        self.framework()
            .app
            .borrow_mut()
            .activity_records
            .iter_mut()
            .find(|record| record.activity == *activity)
            .map(use_record)
    }

    fn activity_state(&self, activity: &DexValue) -> Option<FragmentState> {
        self.with_activity_record(activity, |record| record.state)
    }

    fn set_activity_state(&self, activity: &DexValue, state: FragmentState) {
        self.with_activity_record(activity, |record| record.state = state);
    }

    fn take_activity_results(&self, activity: &DexValue) -> Vec<ActivityResult> {
        self.with_activity_record(activity, |record| std::mem::take(&mut record.results))
            .unwrap_or_default()
    }

    fn activity_is_on_stack(&self, activity: &DexValue) -> bool {
        self.framework()
            .app
            .borrow()
            .activity_stack
            .iter()
            .any(|entry| entry.receiver == *activity)
    }

    // cite: frameworks-base Activity.java#performPause, performStop, performDestroy
    // cite: frameworks-base ActivityThread.java#callActivityOnStop, isPreP
    fn lower_activity_state(
        &self,
        activity: &DexValue,
        target: FragmentState,
        depth: usize,
    ) -> Result<()> {
        use FragmentState::{Created, Initializing, Resumed, Started, Stopped};
        const VERSION_CODES_P: i32 = 28;
        let Some(class_descriptor) = value_class_descriptor(activity) else {
            return Ok(());
        };
        for (from, method_name, event, next) in [
            (Resumed, "onPause", "Paused", Started),
            (Started, "onStop", "Stopped", Stopped),
            (Created, "onDestroy", "Destroyed", Initializing),
        ] {
            let reached = self
                .activity_state(activity)
                .is_some_and(|state| state >= from);
            if next < target || !reached {
                continue;
            }
            let saves_state = method_name == "onStop"
                && self.activity_is_on_stack(activity)
                && self.with_activity_record(activity, |record| record.saved_state.is_none())
                    == Some(true);
            let saves_before_stop = self.target_sdk_version() < VERSION_CODES_P;
            if saves_state && saves_before_stop {
                self.save_activity_state(class_descriptor, activity, depth + 1)?;
            }
            let notify = |callback: String| {
                self.dispatch_activity_lifecycle_callbacks(activity, &callback, None, depth + 1)
            };
            notify(format!("onActivityPre{event}"))?;
            self.dispatch_activity_fragments_state(activity, next, depth + 1)?;
            self.dispatch_optional_activity_lifecycle_callback(
                class_descriptor,
                activity,
                method_name,
                depth + 1,
            )?;
            notify(format!("onActivity{event}"))?;
            notify(format!("onActivityPost{event}"))?;
            self.set_activity_state(activity, next);
            if saves_state && !saves_before_stop {
                self.save_activity_state(class_descriptor, activity, depth + 1)?;
            }
        }
        Ok(())
    }

    pub(crate) fn dispatch_activity_task(&self, task: ActivityTask, depth: usize) -> Result<()> {
        match task {
            ActivityTask::Launch(launch) => self.dispatch_activity_launch(launch, depth),
            // cite: frameworks-base ActivityRecord.java#finishIfPossible, completeFinishing
            ActivityTask::Finish(activity) => {
                self.lower_activity_state(&activity, FragmentState::Started, depth)?;
                self.post_main_thread_activity_task(ActivityTask::Settle);
                self.post_main_thread_activity_task(ActivityTask::Destroy(activity));
                Ok(())
            }
            ActivityTask::Settle => self.settle_activity_states(depth),
            ActivityTask::Destroy(activity) => self.destroy_activity(&activity, depth),
        }
    }

    // cite: frameworks-base ActivityThread.java#performDestroyActivity
    fn destroy_activity(&self, activity: &DexValue, depth: usize) -> Result<()> {
        self.lower_activity_state(activity, FragmentState::Initializing, depth)?;
        let mut app = self.framework().app.borrow_mut();
        app.activity_lifecycle_callbacks
            .remove(&map_identity_key(activity));
        app.activity_records
            .retain(|record| record.activity != *activity);
        Ok(())
    }

    // cite: frameworks-base EnsureActivitiesVisibleHelper.java#process, setActivityVisibilityState
    // cite: frameworks-base TransactionExecutorHelper.java#getLifecyclePath
    // cite: frameworks-base Activity.java#performRestart
    fn settle_activity_states(&self, depth: usize) -> Result<()> {
        if self.relaunch_top_activity(depth)? {
            return Ok(());
        }
        let activities: Vec<(String, DexValue)> = self
            .framework()
            .app
            .borrow()
            .activity_stack
            .iter()
            .rev()
            .map(|entry| (entry.class_descriptor.clone(), entry.receiver.clone()))
            .collect();
        let mut visible = true;
        for (index, (class_descriptor, activity)) in activities.iter().enumerate() {
            if !visible {
                self.lower_activity_state(activity, FragmentState::Stopped, depth)?;
                continue;
            }
            visible = !self.activity_occludes_parent(class_descriptor);
            if self.activity_state(activity) == Some(FragmentState::Stopped) {
                self.dispatch_optional_activity_lifecycle_callback(
                    class_descriptor,
                    activity,
                    "onRestart",
                    depth + 1,
                )?;
                self.dispatch_activity_start(class_descriptor, activity, depth)?;
            }
            if index == 0 && self.activity_state(activity) == Some(FragmentState::Started) {
                self.dispatch_activity_resume(class_descriptor, activity, depth)?;
            }
        }
        Ok(())
    }

    // cite: frameworks-base ActivityThread.java#handleRelaunchActivityInner
    fn relaunch_top_activity(&self, depth: usize) -> Result<bool> {
        let top = self
            .framework()
            .app
            .borrow()
            .activity_stack
            .last()
            .filter(|top| top.needs_recreate)
            .map(|top| (top.class_descriptor.clone(), top.receiver.clone()));
        let Some((class_descriptor, activity)) = top else {
            return Ok(false);
        };
        let intent_field = DexFieldId {
            class_descriptor: "Landroid/app/Activity;".to_owned(),
            name: "mIntent".to_owned(),
            type_descriptor: "Landroid/content/Intent;".to_owned(),
        };
        let intent = self.read_stored_instance_field(&activity, &intent_field);
        self.write_stored_instance_field(
            &activity,
            &activity_flag_field("mChangingConfigurations"),
            DexValue::Int(1),
        );
        self.lower_activity_state(&activity, FragmentState::Stopped, depth + 1)?;
        if !self.activity_is_on_stack(&activity) {
            return Ok(true);
        }
        let results = self.take_activity_results(&activity);
        let mut saved_state = self
            .with_activity_record(&activity, |record| record.saved_state.take())
            .flatten();
        if self.activity_has_managed_fragments(&activity) {
            crate::missing::record(
                "Landroid/app/FragmentManager;.restoreAllState",
                "a recreated activity with platform fragments starts without its saved state",
            );
            saved_state = None;
        }
        let result_target = self
            .remove_activity(&activity, depth + 1)?
            .map(|result| (result.launcher, result.request_code));
        self.destroy_activity(&activity, depth + 1)?;
        let launch = ActivityLaunch {
            class_descriptor,
            intent,
            result_target,
            results,
            saved_state,
        };
        self.dispatch_activity_launch(launch, depth + 1)?;
        Ok(true)
    }

    // cite: frameworks-base ActivityRecord.java#mOccludesParent
    fn activity_occludes_parent(&self, class_descriptor: &str) -> bool {
        let Some(resource_id) = self
            .activity_theme(class_descriptor)
            .or(self.application_theme())
        else {
            return true;
        };
        let theme = crate::theme::LayoutTheme {
            styles: vec![crate::theme::LayoutThemeStyle {
                resource_id,
                force: true,
            }],
            config: self.resource_resolution_config(),
        };
        !crate::theme::theme_is_translucent_or_floating(self.resource_table(), &theme)
    }

    fn dispatch_optional_activity_lifecycle_callback(
        &self,
        class_descriptor: &str,
        activity_receiver: &DexValue,
        method_name: &str,
        depth: usize,
    ) -> Result<()> {
        self.dispatch_activity_method(
            class_descriptor,
            activity_receiver,
            method_name,
            None,
            depth,
        )
    }

    fn dispatch_activity_method(
        &self,
        class_descriptor: &str,
        activity_receiver: &DexValue,
        method_name: &str,
        bundle: Option<DexValue>,
        depth: usize,
    ) -> Result<()> {
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: if bundle.is_some() { "VL" } else { "V" }.to_owned(),
                return_type: "V".to_owned(),
                parameters: bundle
                    .iter()
                    .map(|_| "Landroid/os/Bundle;".to_owned())
                    .collect(),
            },
        };
        let arguments: Vec<DexValue> = [activity_receiver.clone()]
            .into_iter()
            .chain(bundle)
            .collect();
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(());
        };
        let result = self.execute_method(None, &resolved, Some(&arguments), depth)?;

        match result {
            DexExecutionResult::Void => return Ok(()),
            DexExecutionResult::Parked(execution) => {
                return self.complete_parked_current_thread(execution, depth);
            }
            DexExecutionResult::Throw(ref exception) => {
                let detail = self
                    .read_stored_instance_field(
                        exception,
                        &DexFieldId {
                            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                            type_descriptor: "Ljava/lang/String;".to_owned(),
                            name: "detailMessage".to_owned(),
                        },
                    )
                    .and_then(|value| self.char_sequence_text(&value));
                return Err(FenestraError::new(format!(
                    "Activity lifecycle callback threw uncaught exception\nclass: {}\nmethod: {}\nresult: {}{}",
                    resolved.class_descriptor,
                    resolved.method.display_signature(),
                    result,
                    detail
                        .as_deref()
                        .map(|msg| format!("\nmessage: {msg}"))
                        .unwrap_or_default()
                )));
            }
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => {}
        }

        Err(FenestraError::new(format!(
            "Activity lifecycle callback returned a value\nclass: {}\nmethod: {}\nresult: {}",
            resolved.class_descriptor,
            resolved.method.display_signature(),
            result
        )))
    }

    pub(crate) fn register_activity_lifecycle_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }

        let activity_key = map_identity_key(&invocation.arguments[0]);
        let callback = invocation.arguments[1].clone();
        let mut runtime = self.framework().app.borrow_mut();
        let callbacks = runtime
            .activity_lifecycle_callbacks
            .entry(activity_key)
            .or_default();
        if !callbacks.contains(&callback) {
            callbacks.push(callback);
        }

        Some(())
    }

    fn dispatch_activity_lifecycle_callbacks(
        &self,
        activity_receiver: &DexValue,
        method_name: &str,
        bundle: Option<DexValue>,
        depth: usize,
    ) -> Result<()> {
        let activity_key = map_identity_key(activity_receiver);
        let callbacks = self
            .framework()
            .app
            .borrow()
            .activity_lifecycle_callbacks
            .get(&activity_key)
            .cloned()
            .unwrap_or_default();

        for callback in callbacks {
            self.dispatch_single_activity_lifecycle_callback(
                callback,
                activity_receiver.clone(),
                method_name,
                bundle.clone(),
                depth + 1,
            )?;
        }

        Ok(())
    }

    fn dispatch_single_activity_lifecycle_callback(
        &self,
        callback: DexValue,
        activity_receiver: DexValue,
        method_name: &str,
        bundle: Option<DexValue>,
        depth: usize,
    ) -> Result<()> {
        let Some(callback_descriptor) = value_class_descriptor(&callback) else {
            return Err(FenestraError::new(format!(
                "Activity lifecycle callback dispatch requires an object-backed callback\ncallback: {callback}"
            )));
        };
        let mut parameters = vec!["Landroid/app/Activity;".to_owned()];
        let mut arguments = vec![callback.clone(), activity_receiver];

        if let Some(bundle) = bundle {
            parameters.push("Landroid/os/Bundle;".to_owned());
            arguments.push(bundle);
        }

        let method = DexMethodId {
            class_descriptor: callback_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: format!("V{}", "L".repeat(parameters.len())),
                return_type: "V".to_owned(),
                parameters,
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(callback_descriptor, &method)?
        else {
            return Ok(());
        };
        let result = self.execute_method(None, &resolved, Some(&arguments), depth)?;

        match result {
            DexExecutionResult::Void => return Ok(()),
            DexExecutionResult::Parked(execution) => {
                return self.complete_parked_current_thread(execution, depth);
            }
            DexExecutionResult::Throw(ref exception) => {
                let detail = self
                    .read_stored_instance_field(
                        exception,
                        &DexFieldId {
                            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                            type_descriptor: "Ljava/lang/String;".to_owned(),
                            name: "detailMessage".to_owned(),
                        },
                    )
                    .and_then(|value| self.char_sequence_text(&value));
                return Err(FenestraError::new(format!(
                    "Activity lifecycle callback threw uncaught exception\nclass: {}\nmethod: {}\nresult: {}{}",
                    resolved.class_descriptor,
                    resolved.method.display_signature(),
                    result,
                    detail
                        .as_deref()
                        .map(|msg| format!("\nmessage: {msg}"))
                        .unwrap_or_default()
                )));
            }
            DexExecutionResult::Int(_) | DexExecutionResult::Value(_) => {}
        }

        Err(FenestraError::new(format!(
            "Activity lifecycle callback returned a value\nclass: {}\nmethod: {}\nresult: {}",
            resolved.class_descriptor,
            resolved.method.display_signature(),
            result
        )))
    }

    // cite: frameworks-base PhoneWindow.java#mContentParent
    pub(crate) fn activity_content_children(&self, activity: &DexValue) -> Vec<DexValue> {
        let key = map_identity_key(activity);
        let app = self.framework().app.borrow();
        let above = app
            .activity_stack
            .iter()
            .position(|entry| map_identity_key(&entry.receiver) == key)
            .and_then(|position| app.activity_stack.get(position + 1));
        if let Some(above) = above {
            return above.content_view_children_snapshot.clone();
        }
        self.content_view_children()
    }

    fn content_view_children(&self) -> Vec<DexValue> {
        self.framework()
            .view
            .borrow()
            .view_group_children
            .get_value(&view_reference(ANDROID_CONTENT_VIEW_ID))
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn push_activity(
        &self,
        class_descriptor: String,
        receiver: DexValue,
        method_signature: String,
    ) {
        // cite: frameworks-base Activity.java#attach
        let content_view_children_snapshot = self.content_view_children();
        self.reset_window_decor_tree();

        let object_start = self.next_object_id_peek();
        let (
            runtime_view_root_start,
            layout_managed_view_start,
            view_lookup_start,
            adapter_rows_snapshot,
            adapter_item_clicks_snapshot,
        ) = {
            let view = self.framework().view.borrow();
            (
                view.runtime_view_roots.len(),
                view.layout_managed_views.len(),
                view.view_lookup_ids.len(),
                view.adapter_rows.clone(),
                view.adapter_item_clicks.clone(),
            )
        };
        self.framework()
            .graphics
            .borrow_mut()
            .runtime_canvas_frames
            .clear();
        let receiver_key = map_identity_key(&receiver);
        let display_size = self.display_size();
        {
            let mut window_state = self.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            let mut params = WindowLayoutParams::default();
            params.window_type = window_manager::TYPE_BASE_APPLICATION;
            window_state.add_or_update_window(WindowRegistration {
                key: receiver_key.clone(),
                token_key: receiver_key.clone(),
                parent_token_key: None,
                owner_activity_key: Some(receiver_key.clone()),
                kind: WindowKind::Activity,
                layout_params: params,
                measured_size: None,
                root_view: None,
                root_view_key: None,
                root_class_descriptor: Some(class_descriptor.clone()),
                dialog_obj: None,
                popup_obj: None,
                popup_anchor: None,
                toast_content: None,
                cancel_on_touch_outside: false,
                cancelable: false,
            });
        }

        let mut app = self.framework().app.borrow_mut();
        app.activity_records.push(ActivityRecord {
            activity: receiver.clone(),
            state: FragmentState::Initializing,
            results: Vec::new(),
            saved_state: None,
        });
        let content_layout_start = app.content_layouts.len();
        let inflated_layout_start = app.inflated_layouts.len();
        let dialog_content_layout_start = app.dialog_content_layouts.len();

        app.activity_receiver = Some(receiver.clone());
        app.active_menu_overlays.clear();
        app.active_dialog_overlays.clear();
        app.activity_stack.push(RuntimeActivity {
            class_descriptor,
            receiver,
            method_signature,
            result: "pending".to_owned(),
            object_start,
            content_layout_start,
            inflated_layout_start,
            initial_inflated_layout_end: inflated_layout_start,
            dialog_content_layout_start,
            runtime_view_root_start,
            layout_managed_view_start,
            view_lookup_start,
            saved_chrome: None,
            result_target: None,
            result_code: 0,
            result_intent: None,
            adapter_rows_snapshot,
            adapter_item_clicks_snapshot,
            content_view_children_snapshot,
            fragment_state: crate::framework::state::FragmentState::Initializing,
            fragment_manager: None,
            support_fragment_manager: None,
            attached_fragment_managers: Vec::new(),
            needs_recreate: false,
        });
    }

    pub(crate) fn start_activity_for_result(
        &self,
        invocation: &DexInvocation,
        request_code: i32,
    ) -> Result<()> {
        let result_target = self
            .active_activity_receiver()
            .map(|launcher| (launcher, request_code));
        self.start_activity_from_intent(invocation, result_target)
    }

    pub(crate) fn set_activity_result(&self, result_code: i32, result_intent: Option<DexValue>) {
        if let Some(active) = self.framework().app.borrow_mut().activity_stack.last_mut() {
            active.result_code = result_code;
            if let Some(intent) = result_intent {
                active.result_intent = Some(intent);
            }
        }
    }

    fn deliver_activity_result(
        &self,
        activity: &DexValue,
        result: ActivityResult,
        depth: usize,
    ) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(activity) else {
            return Ok(());
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "onActivityResult".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VIIL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "I".to_owned(),
                    "I".to_owned(),
                    "Landroid/content/Intent;".to_owned(),
                ],
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(());
        };
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[
                activity.clone(),
                DexValue::Int(result.request_code),
                DexValue::Int(result.result_code),
                result.data.unwrap_or(DexValue::Null),
            ]),
            depth + 1,
        )?;
        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "Activity.onActivityResult parked without a guest-thread scheduler",
                ))
            }
            result => Err(FenestraError::new(format!(
                "Activity.onActivityResult did not complete normally\nresult: {result}"
            ))),
        }
    }

    pub(crate) fn finish_active_activity(&self, result: String) {
        let mut runtime = self.framework().app.borrow_mut();
        let initial_inflated_layout_end = runtime.inflated_layouts.len();

        if let Some(activity) = runtime.activity_stack.last_mut() {
            activity.result = result;
            activity.initial_inflated_layout_end = initial_inflated_layout_end;
        }
    }

    // cite: frameworks-base Activity.java#finish, mFinished
    // cite: frameworks-base ActivityRecord.java#finishActivityResults
    pub(crate) fn finish_activity(&self, invocation: &DexInvocation, depth: usize) -> Result<()> {
        let [activity] = invocation.arguments.as_slice() else {
            return Err(FenestraError::new(format!(
                "Activity.finish expected one receiver argument, got {}",
                invocation.arguments.len()
            )));
        };
        let finished = activity_flag_field("mFinished");
        if self.read_stored_instance_field(activity, &finished) == Some(DexValue::Int(1)) {
            return Ok(());
        }
        self.write_stored_instance_field(activity, &finished, DexValue::Int(1));
        if let Some(result) = self.remove_activity(activity, depth)? {
            let launcher = result.launcher.clone();
            self.with_activity_record(&launcher, |record| record.results.push(result));
        }
        self.post_main_thread_activity_task(ActivityTask::Finish(activity.clone()));
        Ok(())
    }

    fn remove_activity(&self, receiver: &DexValue, depth: usize) -> Result<Option<ActivityResult>> {
        if !dex_value_is_object_like(receiver) {
            return Err(FenestraError::new(format!(
                "Activity.finish requires an object-backed Activity receiver\nreceiver: {receiver}"
            )));
        }

        self.destroy_activity_fragments(receiver, depth + 1)?;
        let receiver_key = map_identity_key(receiver);
        let result = {
            let mut app = self.framework().app.borrow_mut();
            let Some(active_activity) = app.activity_stack.last() else {
                return Err(FenestraError::new(
                    "Activity.finish has no active Activity on the runtime stack",
                ));
            };
            if map_identity_key(&active_activity.receiver) != receiver_key {
                let mut result = None;
                // cite: frameworks-base Activity.java#finish
                if let Some(pos) = app
                    .activity_stack
                    .iter()
                    .rposition(|activity| map_identity_key(&activity.receiver) == receiver_key)
                {
                    let finished = app.activity_stack.remove(pos);
                    result = finished.pending_result();
                    let object_end = app
                        .activity_stack
                        .get(pos)
                        .map(|next| next.object_start)
                        .unwrap_or_else(|| self.next_object_id_peek());
                    if finished.object_start < object_end {
                        app.finished_object_ranges
                            .push((finished.object_start, object_end));
                    }
                    if let Some(above) = app.activity_stack.get_mut(pos) {
                        above.content_view_children_snapshot =
                            finished.content_view_children_snapshot;
                    }
                    let closed_windows = self
                        .framework()
                        .window
                        .borrow_mut()
                        .close_all_for_owner(&receiver_key);
                    if !closed_windows.is_empty() {
                        let closed_root_keys: HashSet<String> = closed_windows
                            .iter()
                            .filter_map(|w| w.root_view_key.clone())
                            .collect();
                        if !closed_root_keys.is_empty() {
                            let mut view = self.framework().view.borrow_mut();
                            view.runtime_view_roots
                                .retain(|root| !closed_root_keys.contains(&root.view_key));
                            for root_key in &closed_root_keys {
                                view.view_parents.remove(root_key);
                            }
                            self.framework()
                                .graphics
                                .borrow_mut()
                                .runtime_canvas_frames
                                .retain(|frame| !closed_root_keys.contains(&frame.root_view_key));
                        }
                    }
                }
                return Ok(result);
            }

            let finished = app
                .activity_stack
                .pop()
                .expect("active Activity was checked before pop");
            let object_end = self.next_object_id_peek();
            app.finished_object_ranges
                .push((finished.object_start, object_end));
            let result = finished.pending_result();
            let removed_layouts: HashSet<i32> = app.content_layouts
                [finished.content_layout_start..]
                .iter()
                .chain(app.inflated_layouts[finished.inflated_layout_start..].iter())
                .copied()
                .collect();
            app.content_layouts.truncate(finished.content_layout_start);
            app.inflated_layouts
                .truncate(finished.inflated_layout_start);
            app.dialog_content_layouts
                .truncate(finished.dialog_content_layout_start);
            let remaining_layouts: HashSet<i32> = app
                .content_layouts
                .iter()
                .chain(app.inflated_layouts.iter())
                .copied()
                .collect();
            {
                let content_view_key = map_identity_key(&view_reference(ANDROID_CONTENT_VIEW_ID));
                let mut view = self.framework().view.borrow_mut();
                for layout_id in &removed_layouts {
                    if !remaining_layouts.contains(layout_id) {
                        view.inflated_layout_roots.remove(layout_id);
                    }
                }
                view.inflated_view_children.retain(|(owner_key, _), _| {
                    layout_id_from_identity_key(owner_key).is_none_or(|lid| {
                        !removed_layouts.contains(&lid) || remaining_layouts.contains(&lid)
                    })
                });
                view.view_lookup_ids.truncate(finished.view_lookup_start);
                let root_start = finished
                    .runtime_view_root_start
                    .min(view.runtime_view_roots.len());
                view.runtime_view_roots.truncate(root_start);
                let managed_start = finished
                    .layout_managed_view_start
                    .min(view.layout_managed_views.len());
                view.layout_managed_views.truncate(managed_start);
                if !view.runtime_view_roots.is_empty() {
                    view.request_draw_traversal();
                }
                view.adapter_rows = finished.adapter_rows_snapshot;
                view.adapter_item_clicks = finished.adapter_item_clicks_snapshot;
                // cite: frameworks-base ViewRootImpl.java#setView, dispatchDetachedFromWindow
                let closed = view.view_group_children.remove(&content_view_key);
                for child in closed.iter().flatten() {
                    view.view_parents.remove(&map_identity_key(child));
                }
                let uncovered = finished.content_view_children_snapshot;
                for child in &uncovered {
                    view.view_parents.insert(
                        map_identity_key(child),
                        view_reference(ANDROID_CONTENT_VIEW_ID),
                    );
                }
                if !uncovered.is_empty() {
                    view.view_group_children.insert(content_view_key, uncovered);
                }
            }
            // cite: frameworks-base WindowManagerGlobal.java#closeAll
            let closed_windows = self
                .framework()
                .window
                .borrow_mut()
                .close_all_for_owner(&receiver_key);
            if !closed_windows.is_empty() {
                let closed_root_keys: HashSet<String> = closed_windows
                    .iter()
                    .filter_map(|w| w.root_view_key.clone())
                    .collect();
                if !closed_root_keys.is_empty() {
                    let mut view = self.framework().view.borrow_mut();
                    view.runtime_view_roots
                        .retain(|root| !closed_root_keys.contains(&root.view_key));
                    for root_key in &closed_root_keys {
                        view.view_parents.remove(root_key);
                    }
                    self.framework()
                        .graphics
                        .borrow_mut()
                        .runtime_canvas_frames
                        .retain(|frame| !closed_root_keys.contains(&frame.root_view_key));
                }
            }
            self.framework()
                .graphics
                .borrow_mut()
                .runtime_canvas_frames
                .clear();
            app.active_menu_overlays.clear();
            app.active_dialog_overlays.clear();
            app.action_bar_overflow_open = false;
            app.inflated_preferences.clear();

            let resumed_chrome = app
                .activity_stack
                .last_mut()
                .and_then(|activity| activity.saved_chrome.take());
            if let Some(chrome) = resumed_chrome {
                app.action_bar_title = chrome.action_bar_title;
                app.action_bar_nav_icon = chrome.action_bar_nav_icon;
                app.action_bar_nav_click = chrome.action_bar_nav_click;
                app.action_bar_present = chrome.action_bar_present;
                app.action_bar_home_as_up = chrome.action_bar_home_as_up;
                app.options_menu = chrome.options_menu;
                app.inflated_preferences = chrome.inflated_preferences;
            } else {
                app.action_bar_title = None;
                app.action_bar_nav_icon = None;
                app.action_bar_nav_click = None;
                app.action_bar_present = false;
                app.action_bar_home_as_up = false;
                app.options_menu.clear();
            }

            app.activity_receiver = app
                .activity_stack
                .last()
                .map(|activity| activity.receiver.clone());

            result
        };

        Ok(result)
    }

    // cite: frameworks-base Activity.java#recreate
    // cite: frameworks-base ActivityThread.java#scheduleRelaunchActivity
    pub(crate) fn recreate_activity(&self, invocation: &DexInvocation) {
        let [activity] = invocation.arguments.as_slice() else {
            return;
        };
        if let Some(entry) = self
            .framework()
            .app
            .borrow_mut()
            .activity_stack
            .iter_mut()
            .find(|entry| entry.receiver == *activity)
        {
            entry.needs_recreate = true;
        }
        self.post_main_thread_activity_task(ActivityTask::Settle);
    }

    // cite: androidx AppCompatDelegateImpl.java#setSupportActionBar
    // cite: androidx ToolbarWidgetWrapper.java#setWindowTitle
    // cite: frameworks-base ActivityThread.java#performLaunchActivity
    // cite: frameworks-base PackageItemInfo.java#loadLabel
    pub(crate) fn install_support_toolbar_action_bar(&self) -> Result<()> {
        let title = {
            let runtime = self.framework().app.borrow();
            if runtime.action_bar_title.is_some() {
                None
            } else {
                runtime
                    .activity_stack
                    .last()
                    .map(|activity| activity.class_descriptor.clone())
            }
        };

        if let Some(class_descriptor) = title {
            let label_resource_id = self
                .activity_label(&class_descriptor)
                .or(self.application_label());
            if let Some(label_resource_id) = label_resource_id {
                let label = self
                    .resolve_string_resource_text(label_resource_id)?
                    .ok_or_else(|| {
                        FenestraError::new(format!(
                            "toolbar title string resource 0x{label_resource_id:08x} was not found"
                        ))
                    })?;
                self.framework().app.borrow_mut().action_bar_title = Some(label);
            }
        }

        self.framework().app.borrow_mut().action_bar_present = true;
        Ok(())
    }

    // cite: frameworks-base Activity.java#invalidateOptionsMenu
    // cite: frameworks-base PhoneWindow.java#invalidatePanelMenu
    pub(crate) fn post_invalidate_options_menu(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let activity = invocation.arguments[0].clone();
        self.post_main_thread_invalidate_options_menu(activity);

        Some(())
    }

    pub(crate) fn capture_options_menu(
        &self,
        class_descriptor: &str,
        activity_receiver: &DexValue,
        depth: usize,
    ) -> Result<()> {
        self.framework().app.borrow_mut().options_menu.clear();

        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "onCreateOptionsMenu".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "ZL".to_owned(),
                return_type: "Z".to_owned(),
                parameters: vec!["Landroid/view/Menu;".to_owned()],
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(());
        };

        let menu = self.allocate_object("Landroid/view/Menu;".to_owned());
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[activity_receiver.clone(), menu.clone()]),
            depth + 1,
        )?;
        match result {
            DexExecutionResult::Void | DexExecutionResult::Int(_) => {}
            DexExecutionResult::Value(_) | DexExecutionResult::Throw(_) => {
                return Err(FenestraError::new(
                    "Activity.onCreateOptionsMenu did not complete normally",
                ));
            }
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                return Err(FenestraError::new(
                    "Activity.onCreateOptionsMenu did not complete normally",
                ));
            }
        }

        self.invoke_prepare_options_menu(class_descriptor, activity_receiver, &menu, depth)?;

        let menu_key = map_identity_key(&menu);
        let items = self
            .framework()
            .app
            .borrow()
            .menus
            .get(&menu_key)
            .map(|menu| menu.items.clone())
            .unwrap_or_default();
        self.framework().app.borrow_mut().options_menu = items;

        Ok(())
    }

    fn invoke_prepare_options_menu(
        &self,
        class_descriptor: &str,
        activity_receiver: &DexValue,
        menu: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "onPrepareOptionsMenu".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "ZL".to_owned(),
                return_type: "Z".to_owned(),
                parameters: vec!["Landroid/view/Menu;".to_owned()],
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(());
        };

        let result = self.execute_method(
            None,
            &resolved,
            Some(&[activity_receiver.clone(), menu.clone()]),
            depth + 1,
        )?;
        match result {
            DexExecutionResult::Void | DexExecutionResult::Int(_) => Ok(()),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(
                    "Activity.onPrepareOptionsMenu parked without a guest-thread scheduler",
                ))
            }
            result => Err(FenestraError::new(format!(
                "Activity.onPrepareOptionsMenu did not complete normally\nresult: {result}"
            ))),
        }
    }

    pub(crate) fn resolve_activity_title(&self, class_descriptor: &str) -> Result<Option<String>> {
        let Some(label) = self
            .activity_label(class_descriptor)
            .or_else(|| self.application_label())
        else {
            return Ok(None);
        };

        let title = self.resolve_string_resource_text(label)?.ok_or_else(|| {
            FenestraError::new(format!(
                "activity label string resource 0x{label:08x} was not found"
            ))
        })?;
        Ok(Some(title))
    }

    pub(crate) fn active_activity_receiver(&self) -> Option<DexValue> {
        let runtime = self.framework().app.borrow();

        runtime
            .activity_stack
            .last()
            .map(|activity| activity.receiver.clone())
            .or_else(|| runtime.activity_receiver.clone())
    }

    pub(crate) fn dialog_init(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }
        let DexValue::Int(theme_resource_id) = invocation.arguments[2] else {
            return None;
        };

        // cite: frameworks-base Dialog.java#Dialog
        let dialog_context = if theme_resource_id != 0 {
            let wrapped = self.allocate_object("Landroid/view/ContextThemeWrapper;".to_owned());
            let wrap_inv = DexInvocation {
                kind: DexInvokeKind::Direct,
                range: false,
                method_index: 0,
                argument_registers: smallvec::SmallVec::new(),
                arguments: smallvec::smallvec![
                    wrapped.clone(),
                    invocation.arguments[1].clone(),
                    DexValue::Int(theme_resource_id),
                ],
            };
            let _ = self.context_theme_wrapper_init(&wrap_inv);
            wrapped
        } else {
            invocation.arguments[1].clone()
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_context_field(),
            dialog_context,
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_theme_resource_field(),
            DexValue::Int(theme_resource_id),
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_window_field(),
            dialog_window_reference(&invocation.arguments[0]),
        );

        Some(())
    }

    pub(crate) fn dialog_context(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(
            self.read_stored_instance_field(&invocation.arguments[0], &dialog_context_field())
                .unwrap_or(DexValue::Null),
        )
    }

    // cite: frameworks-base Dialog.java#setContentView
    pub(crate) fn dialog_content_view(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let dialog = invocation.arguments.first()?;
        if !dex_value_is_object_like(dialog) {
            return None;
        }

        self.read_stored_instance_field(dialog, &dialog_content_view_field())
    }

    // cite: frameworks-base Dialog.java#findViewById
    pub(crate) fn dialog_stored_content_view(&self, receiver: &DexValue) -> Option<DexValue> {
        if !dex_value_is_object_like(receiver) {
            return None;
        }

        match self.read_stored_instance_field(receiver, &dialog_content_view_field())? {
            value @ (DexValue::Object(_) | DexValue::Reference(_)) => Some(value),
            _ => None,
        }
    }

    // cite: frameworks-base WindowManagerGlobal.java#addView
    pub(crate) fn register_runtime_view_root(&self, view: &DexValue) {
        let Some(class_descriptor) = value_class_descriptor(view) else {
            return;
        };
        let view_key = map_identity_key(view);

        {
            let mut view_state = self.framework().view.borrow_mut();
            if !view_state
                .runtime_view_roots
                .iter()
                .any(|root| root.view_key == view_key)
            {
                view_state.runtime_view_roots.push(DexRuntimeViewRoot {
                    view_key,
                    class_descriptor: class_descriptor.to_owned(),
                });
            }
        }
        self.framework()
            .view
            .borrow_mut()
            .request_layout_traversal();
    }

    pub(crate) fn write_dialog_content_view(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() < 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        if !self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_content_view_field(),
            invocation.arguments[1].clone(),
        ) {
            return None;
        }

        // cite: frameworks-base Dialog.java#setContentView
        // cite: frameworks-base PhoneWindow.java#setContentView
        let dialog_key = map_identity_key(&invocation.arguments[0]);
        self.dialog_window_set_content_view(
            &dialog_key,
            invocation.arguments[1].clone(),
            invocation.arguments.get(2),
        )
    }

    // cite: frameworks-base Dialog.java#setContentView
    // cite: frameworks-base PhoneWindow.java#setContentView
    pub(crate) fn dialog_set_content_view_by_resource(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<()>> {
        if invocation.arguments.len() != 2 {
            return Ok(None);
        }
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return Ok(None);
        }
        let DexValue::Int(layout_id) = invocation.arguments[1] else {
            return Ok(None);
        };

        let root = self.layout_reference_for_id(layout_id);
        self.register_initialized_layout_tree(layout_id, &root, depth + 1)?;

        let content_invocation = DexInvocation {
            arguments: smallvec::smallvec![invocation.arguments[0].clone(), root],
            ..invocation.clone()
        };
        Ok(self.write_dialog_content_view(&content_invocation))
    }

    pub(crate) fn dialog_window(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        if let Some(value) =
            self.read_stored_instance_field(&invocation.arguments[0], &dialog_window_field())
        {
            return Some(value);
        }

        let value = dialog_window_reference(&invocation.arguments[0]);
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_window_field(),
            value.clone(),
        );

        Some(value)
    }

    pub(crate) fn write_dialog_bool_field(
        &self,
        invocation: &DexInvocation,
        field: &DexFieldId,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            field,
            DexValue::Int(if value == 0 { 0 } else { 1 }),
        )
        .then_some(())
    }

    pub(crate) fn write_dialog_cancelable(&self, invocation: &DexInvocation) -> Option<()> {
        self.write_dialog_bool_field(invocation, &dialog_cancelable_field())
    }

    pub(crate) fn write_dialog_canceled_on_touch_outside(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        self.write_dialog_bool_field(invocation, &dialog_canceled_on_touch_outside_field())
    }

    pub(crate) fn write_dialog_nullable_object_field(
        &self,
        invocation: &DexInvocation,
        field: &DexFieldId,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_nullable_object_like(&invocation.arguments[1]) {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            field,
            invocation.arguments[1].clone(),
        )
        .then_some(())
    }

    pub(crate) fn write_dialog_on_cancel_listener(&self, invocation: &DexInvocation) -> Option<()> {
        self.write_dialog_nullable_object_field(invocation, &dialog_on_cancel_listener_field())
    }

    pub(crate) fn write_dialog_on_dismiss_listener(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        self.write_dialog_nullable_object_field(invocation, &dialog_on_dismiss_listener_field())
    }

    // cite: frameworks-base Dialog.java#show
    pub(crate) fn dialog_show_with_overlay(
        &self,
        invocation: &DexInvocation,
        push_overlay: bool,
    ) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let dialog = invocation.arguments[0].clone();
        let dialog_key = map_identity_key(&dialog);
        let overlay = push_overlay.then(|| runtime_dialog_overlay_from_graph(self, &dialog));

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_showing_field(),
            DexValue::Int(1),
        )
        .then_some(())?;

        let window_ref = self
            .read_stored_instance_field(&dialog, &dialog_window_field())
            .unwrap_or_else(|| dialog_window_reference(&dialog));
        let mut params = self
            .read_stored_instance_field(&window_ref, &window_layout_params_field())
            .map(|lp| window_manager::read_layout_params_from_vm(self, &lp))
            .unwrap_or_else(|| {
                let mut defaults = WindowLayoutParams::default();
                defaults.window_type = window_manager::TYPE_APPLICATION_ATTACHED_DIALOG;
                defaults.flags = window_manager::FLAG_DIM_BEHIND;
                defaults.dim_amount = 0.6;
                defaults.width = window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
                defaults.height = window_manager::LAYOUT_PARAMS_WRAP_CONTENT;
                defaults.gravity = window_manager::GRAVITY_CENTER;
                defaults
            });
        if params.window_type == window_manager::TYPE_APPLICATION {
            params.window_type = window_manager::TYPE_APPLICATION_ATTACHED_DIALOG;
        }
        let cancelable = !matches!(
            self.read_stored_instance_field(&dialog, &dialog_cancelable_field()),
            Some(DexValue::Int(0))
        );
        let cancel_on_touch_outside = !matches!(
            self.read_stored_instance_field(&dialog, &dialog_canceled_on_touch_outside_field()),
            Some(DexValue::Int(0))
        );
        let content_view = self.dialog_content_view(invocation);
        let root_view_key = content_view.as_ref().map(map_identity_key);
        let root_class_descriptor = content_view
            .as_ref()
            .and_then(|v| value_class_descriptor(v).map(str::to_owned));
        let owner_activity_key = self
            .active_activity_receiver()
            .map(|receiver| map_identity_key(&receiver));
        let display_size = self.display_size();
        {
            let mut window_state = self.framework().window.borrow_mut();
            window_state.set_display_size(display_size.width(), display_size.height());
            window_state.add_or_update_window(WindowRegistration {
                key: dialog_key.clone(),
                token_key: dialog_key,
                parent_token_key: owner_activity_key.clone(),
                owner_activity_key,
                kind: WindowKind::Dialog,
                layout_params: params,
                measured_size: None,
                root_view: content_view,
                root_view_key,
                root_class_descriptor,
                dialog_obj: Some(dialog),
                popup_obj: None,
                popup_anchor: None,
                toast_content: None,
                cancel_on_touch_outside,
                cancelable,
            });
        }

        let Some(overlay) = overlay else {
            return Some(());
        };

        let mut runtime = self.framework().app.borrow_mut();
        runtime
            .active_dialog_overlays
            .retain(|active| active.dialog_key != overlay.dialog_key);
        let dialog_content_layout_start = runtime
            .activity_stack
            .last()
            .map(|activity| activity.dialog_content_layout_start)
            .unwrap_or(0);
        for layout_id in &overlay.content_layouts {
            if !runtime.dialog_content_layouts[dialog_content_layout_start..].contains(layout_id) {
                runtime.dialog_content_layouts.push(*layout_id);
            }
        }
        runtime.active_dialog_overlays.push(overlay);

        Some(())
    }

    // cite: frameworks-base Dialog.java#dismissDialog
    pub(crate) fn dialog_dismiss(
        &self,
        invocation: &DexInvocation,
        content_view: Option<&DexValue>,
    ) -> Option<()> {
        if invocation.arguments.is_empty() {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &dialog_showing_field(),
            DexValue::Int(0),
        );

        let dialog_key = map_identity_key(&invocation.arguments[0]);
        let removed_windows = self
            .framework()
            .window
            .borrow_mut()
            .remove_window(&dialog_key);
        self.framework()
            .app
            .borrow_mut()
            .active_dialog_overlays
            .retain(|active| active.dialog_key != dialog_key);

        let mut removed_keys = HashSet::new();
        for removed in &removed_windows {
            if let Some(root_key) = &removed.root_view_key {
                removed_keys.insert(root_key.clone());
            }
        }
        if let Some(content_view) = content_view {
            removed_keys.insert(map_identity_key(content_view));
        }
        if !removed_keys.is_empty() {
            {
                let mut view = self.framework().view.borrow_mut();
                view.runtime_view_roots
                    .retain(|root| !removed_keys.contains(&root.view_key));
                for view_key in &removed_keys {
                    view.view_parents.remove(view_key);
                }
            }
            self.framework()
                .graphics
                .borrow_mut()
                .runtime_canvas_frames
                .retain(|frame| !removed_keys.contains(&frame.root_view_key));
        }
        self.framework()
            .view
            .borrow_mut()
            .request_layout_traversal();

        Some(())
    }

    pub(crate) fn dialog_on_dismiss_listener(&self, dialog: &DexValue) -> Option<DexValue> {
        self.read_stored_instance_field(dialog, &dialog_on_dismiss_listener_field())
    }

    pub(crate) fn dialog_on_cancel_listener(&self, dialog: &DexValue) -> Option<DexValue> {
        self.read_stored_instance_field(dialog, &dialog_on_cancel_listener_field())
    }

    pub(crate) fn dialog_is_showing(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        match self.read_stored_instance_field(&invocation.arguments[0], &dialog_showing_field()) {
            Some(DexValue::Int(value)) => Some(if value == 0 { 0 } else { 1 }),
            Some(_) => None,
            None => Some(0),
        }
    }

    pub(crate) fn click_dialog_button(
        &self,
        dialog_index: usize,
        button_index: usize,
    ) -> Result<i32> {
        let (action, input_value, dialog_key) = {
            let mut app = self.framework().app.borrow_mut();
            let Some(dialog) = app.active_dialog_overlays.get(dialog_index) else {
                return Err(FenestraError::new(format!(
                    "dialog button click referenced missing dialog\ndialog index: {dialog_index}"
                )));
            };
            let Some(button) = dialog.buttons.get(button_index) else {
                return Err(FenestraError::new(format!(
                    "dialog button click referenced missing button\ndialog index: {dialog_index}\nbutton index: {button_index}"
                )));
            };
            if !button.enabled {
                return Ok(0);
            }

            let action = button.action.clone();
            let input_value = dialog.input_value.clone();
            let dialog_key = dialog.dialog_key.clone();
            app.active_dialog_overlays.remove(dialog_index);
            (action, input_value, dialog_key)
        };
        self.framework()
            .window
            .borrow_mut()
            .remove_window(&dialog_key);
        self.update_raw_field(
            &dialog_key,
            &dialog_showing_field().display_signature(),
            DexValue::Int(0),
        );

        match action {
            RuntimeDialogButtonAction::CommitEditTextPreference { preference_key } => {
                self.set_edit_text_preference_value(
                    &preference_key,
                    input_value.as_deref().unwrap_or_default(),
                    0,
                )?;
            }
            // cite: androidx AlertController.java#ButtonHandler
            // cite: frameworks-base DialogInterface.java#OnClickListener
            RuntimeDialogButtonAction::DialogInterfaceClick {
                dialog,
                listener,
                which,
            } => {
                self.dispatch_dialog_interface_click(dialog, listener, which)?;
            }
            RuntimeDialogButtonAction::Dismiss => {}
        }

        Ok(1)
    }

    // cite: frameworks-base DialogInterface.java#onClick
    fn dispatch_dialog_interface_click(
        &self,
        dialog: DexValue,
        listener: DexValue,
        which: i32,
    ) -> Result<()> {
        if let Some(class_descriptor) = value_class_descriptor(&listener) {
            let method = DexMethodId {
                class_descriptor: class_descriptor.to_owned(),
                name: "onClick".to_owned(),
                proto: crate::dex::DexProto {
                    shorty: "VLI".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec![
                        "Landroid/content/DialogInterface;".to_owned(),
                        "I".to_owned(),
                    ],
                },
            };
            if let Some(resolved) =
                self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
            {
                let _ = self.execute_method(
                    None,
                    &resolved,
                    Some(&[listener, dialog, DexValue::Int(which)]),
                    0,
                )?;
            }
        }
        Ok(())
    }

    pub(crate) fn click_dialog_item(
        &self,
        dialog_index: usize,
        item_index: usize,
        depth: usize,
    ) -> Result<i32> {
        let (dialog_key, action) = {
            let runtime = self.framework().app.borrow();
            let Some(dialog) = runtime.active_dialog_overlays.get(dialog_index) else {
                return Err(FenestraError::new(format!(
                    "dialog item click referenced missing dialog\ndialog index: {dialog_index}"
                )));
            };
            let Some(item) = dialog.items.get(item_index) else {
                if dialog.input_value.is_some() {
                    return Ok(0);
                }
                return Err(FenestraError::new(format!(
                    "dialog item click referenced missing item\ndialog index: {dialog_index}\nitem index: {item_index}"
                )));
            };
            if !item.enabled {
                return Ok(0);
            }

            (dialog.dialog_key.clone(), item.action.clone())
        };

        match action {
            RuntimeDialogItemAction::None => return Ok(0),
            RuntimeDialogItemAction::ListPreferenceValue {
                preference_key,
                value,
            } => {
                self.set_list_preference_value(&preference_key, &value, depth + 1)?;
            }
            RuntimeDialogItemAction::DialogInterfaceClick {
                dialog,
                listener,
                which,
            } => {
                self.dispatch_dialog_interface_click(dialog, listener, which)?;
            }
            RuntimeDialogItemAction::SpinnerSelection { spinner, position } => {
                self.write_stored_instance_field(
                    &spinner,
                    &adapter_view_selected_position_field(),
                    DexValue::Int(position),
                );
                self.show_spinner_selection(&spinner, depth + 1)?;
            }
        }

        self.framework()
            .app
            .borrow_mut()
            .active_dialog_overlays
            .retain(|dialog| dialog.dialog_key != dialog_key);
        self.framework()
            .window
            .borrow_mut()
            .remove_window(&dialog_key);
        self.update_raw_field(
            &dialog_key,
            &dialog_showing_field().display_signature(),
            DexValue::Int(0),
        );

        Ok(1)
    }

    // cite: frameworks-base Activity.java#attach, getWindow
    pub(crate) fn ensure_activity_window_attached(&self, activity: &DexValue) -> DexValue {
        let window = DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/view/Window;:activity:{}",
            map_identity_key(activity)
        )));
        let callback_field =
            crate::framework::android::view::impls::helpers::window_callback_field();
        if self
            .read_stored_instance_field(&window, &callback_field)
            .is_none()
        {
            let _ = self.write_stored_instance_field(&window, &callback_field, activity.clone());
        }
        window
    }

    // cite: frameworks-base Activity.java#attach, getWindow
    pub(crate) fn activity_window(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        Some(self.ensure_activity_window_attached(&invocation.arguments[0]))
    }

    // cite: frameworks-base Activity.java#setRequestedOrientation
    pub(crate) fn activity_write_requested_orientation(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(requested_orientation) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &activity_requested_orientation_field(),
            DexValue::Int(requested_orientation),
        )
        .then_some(())
    }

    // cite: frameworks-base Activity.java#setShowWhenLocked, setTurnScreenOn
    pub(crate) fn activity_write_window_bool(
        &self,
        invocation: &DexInvocation,
        method_name: &str,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        let name = match method_name {
            "setShowWhenLocked" => "showWhenLocked",
            "setTurnScreenOn" => "turnScreenOn",
            _ => return None,
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &DexFieldId {
                class_descriptor: "Landroid/app/Activity;".to_owned(),
                type_descriptor: "Z".to_owned(),
                name: name.to_owned(),
            },
            DexValue::Int(i32::from(value != 0)),
        )
        .then_some(())
    }

    // cite: frameworks-base Activity.java#getRequestedOrientation
    // cite: frameworks-base ActivityInfo.java#SCREEN_ORIENTATION_UNSPECIFIED
    pub(crate) fn activity_read_requested_orientation(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = self
            .read_stored_instance_field(
                &invocation.arguments[0],
                &activity_requested_orientation_field(),
            )
            .unwrap_or(DexValue::Int(-1));
        let DexValue::Int(requested_orientation) = value else {
            return None;
        };

        Some(requested_orientation)
    }

    pub(crate) fn active_activity_layout_roots(&self) -> Vec<DexValue> {
        let content_layouts = self.active_content_layout_ids();
        content_layouts
            .into_iter()
            .chain(self.attached_inflated_layout_ids())
            .map(|layout_id| self.layout_reference_for_id(layout_id))
            .collect()
    }

    pub(crate) fn active_content_layout_ids(&self) -> Vec<i32> {
        let runtime = self.framework().app.borrow();
        let start = runtime
            .activity_stack
            .last()
            .map(|activity| activity.content_layout_start)
            .unwrap_or(0);
        runtime.content_layouts[start..].to_vec()
    }

    // cite: frameworks-base ViewGroup.java#addView
    pub(crate) fn attached_inflated_layout_ids(&self) -> Vec<i32> {
        let (content_layouts, inflated_layouts) = {
            let app = self.framework().app.borrow();
            let active_activity = app.activity_stack.last();
            let content_layout_start = active_activity
                .map(|activity| activity.content_layout_start)
                .unwrap_or(0);
            let inflated_layout_start = active_activity
                .map(|activity| activity.inflated_layout_start)
                .unwrap_or(0);

            (
                app.content_layouts[content_layout_start..].to_vec(),
                app.inflated_layouts[inflated_layout_start..].to_vec(),
            )
        };
        let adapter_item_layout_ids = self
            .framework()
            .view
            .borrow()
            .adapter_rows
            .values()
            .flat_map(|rows| {
                std::iter::once(rows.item_layout_id)
                    .chain(rows.rows.iter().filter_map(|row| row.layout_id))
            })
            .collect::<std::collections::BTreeSet<i32>>();
        let preference_row_layout_ids = self.preference_row_layout_ids();

        let content_set: std::collections::BTreeSet<i32> =
            content_layouts.iter().copied().collect();
        let reachable = self.content_reachable_view_keys();
        let reachable_layout_ids: std::collections::BTreeSet<i32> = reachable
            .iter()
            .filter_map(|key| layout_root_id_from_identity_key(key))
            .collect();

        inflated_layouts
            .into_iter()
            // cite: frameworks-base ViewGroup.java#getChildAt
            // cite: frameworks-base ListView.java#obtainView
            .filter(|layout_id| !adapter_item_layout_ids.contains(layout_id))
            .filter(|layout_id| !preference_row_layout_ids.contains(layout_id))
            .filter(|layout_id| !self.layout_is_only_in_hidden_views(*layout_id))
            .filter(|layout_id| {
                content_set.contains(layout_id)
                    || reachable_layout_ids.contains(layout_id)
                    || reachable
                        .contains(&map_identity_key(&self.layout_reference_for_id(*layout_id)))
            })
            .collect()
    }

    // cite: frameworks-base ViewGroup.java#dispatchDraw
    // cite: frameworks-base View.java#GONE, INVISIBLE
    fn layout_is_only_in_hidden_views(&self, layout_id: i32) -> bool {
        let state = self.framework().view.borrow();
        let mut holders = state
            .view_parents
            .iter_other()
            .filter(|(key, parent)| {
                layout_id_from_identity_key(key) == Some(layout_id)
                    && layout_id_from_identity_key(&map_identity_key(parent)) != Some(layout_id)
            })
            .map(|(_, parent)| parent)
            .peekable();
        holders.peek().is_some()
            && holders.all(|holder| {
                let mut current = Some(holder);
                let mut seen = HashSet::new();
                while let Some(view) = current {
                    if matches!(
                        self.read_stored_instance_field(view, &view_visibility_field()),
                        Some(DexValue::Int(visibility)) if visibility != 0
                    ) {
                        return true;
                    }
                    let key = map_identity_key(view);
                    current = state.view_parents.get(&key);
                    if !seen.insert(key) {
                        return false;
                    }
                }
                false
            })
    }

    // cite: androidx PreferenceGroupAdapter.java#onCreateViewHolder
    fn preference_row_layout_ids(&self) -> std::collections::BTreeSet<i32> {
        let containers: Vec<(String, Vec<DexValue>)> = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .iter_other()
            .filter(|(_, children)| !children.is_empty())
            .map(|(key, children)| (key.to_owned(), children.clone()))
            .collect();
        containers
            .into_iter()
            .filter(|(key, _)| self.container_key_adapts_preference_group(key))
            .flat_map(|(_, children)| children)
            .filter_map(|child| layout_id_from_view_value(&child))
            .collect()
    }

    // cite: frameworks-base ViewGroup.java#findViewTraversal
    pub(crate) fn content_reachable_view_keys(&self) -> HashSet<String> {
        self.view_keys_reachable_from(vec![map_identity_key(&view_reference(
            ANDROID_CONTENT_VIEW_ID,
        ))])
    }

    // cite: frameworks-base Dialog.java#show
    // cite: frameworks-base ViewGroup.java#findViewTraversal
    pub(crate) fn window_reachable_view_keys(&self) -> HashSet<String> {
        let mut roots = vec![map_identity_key(&view_reference(ANDROID_CONTENT_VIEW_ID))];
        roots.extend(
            self.framework()
                .app
                .borrow()
                .active_dialog_overlays
                .iter()
                .map(|overlay| map_identity_key(&dialog_decor_view_reference(&overlay.dialog_key))),
        );
        self.view_keys_reachable_from(roots)
    }

    fn view_keys_reachable_from(&self, mut stack: Vec<String>) -> HashSet<String> {
        let runtime = self.framework().view.borrow();
        let mut visited = HashSet::new();
        while let Some(key) = stack.pop() {
            if !visited.insert(key.clone()) {
                continue;
            }
            if let Some(children) = runtime.view_group_children.get(&key) {
                for child in children {
                    stack.push(map_identity_key(child));
                }
            }
            for ((parent_key, _), child) in &runtime.inflated_view_children {
                if parent_key == &key {
                    stack.push(map_identity_key(child));
                }
            }
        }
        visited
    }

    pub(crate) fn registered_view_for_receiver(
        &self,
        receiver: &DexValue,
        view_id: i32,
    ) -> Option<DexValue> {
        let receiver_key = map_identity_key(receiver);

        self.framework()
            .view
            .borrow()
            .inflated_view_children
            .get(&(receiver_key, view_id))
            .cloned()
    }

    pub(crate) fn active_registered_view_by_id(&self, view_id: i32) -> Option<DexValue> {
        let roots = self.active_activity_layout_roots();

        roots.into_iter().rev().find_map(|root| {
            let root_key = map_identity_key(&root);
            self.framework()
                .view
                .borrow()
                .inflated_view_children
                .get(&(root_key, view_id))
                .cloned()
        })
    }

    pub(crate) fn active_dialog_registered_view_by_id(&self, view_id: i32) -> Option<DexValue> {
        let dialog_entries = {
            let runtime = self.framework().app.borrow();
            runtime
                .active_dialog_overlays
                .iter()
                .rev()
                .map(|overlay| (overlay.dialog_key.clone(), overlay.content_layouts.clone()))
                .collect::<Vec<_>>()
        };

        for (dialog_key, content_layouts) in dialog_entries {
            let decor = dialog_decor_view_reference(&dialog_key);
            if let Some(view) = self.find_view_in_subtree(&decor, view_id, 0) {
                return Some(view);
            }
            for layout_id in content_layouts.into_iter().rev() {
                let root = self.layout_reference_for_id(layout_id);
                let root_key = map_identity_key(&root);
                if let Some(view) = self
                    .framework()
                    .view
                    .borrow()
                    .inflated_view_children
                    .get(&(root_key, view_id))
                    .cloned()
                {
                    return Some(view);
                }
            }
        }
        None
    }

    pub(crate) fn find_registered_view_by_id(
        &self,
        receiver: &DexValue,
        view_id: i32,
    ) -> Option<DexValue> {
        self.registered_view_for_receiver(receiver, view_id)
            .or_else(|| self.active_registered_view_by_id(view_id))
    }

    pub(crate) fn capture_adapter_row(
        &self,
        row_view: &DexValue,
        item_layout_id: i32,
    ) -> Result<DexAdapterRow> {
        let mut row = DexAdapterRow {
            layout_id: Some(item_layout_id),
            ..DexAdapterRow::default()
        };
        // cite: frameworks-base View.java#setBackgroundColor, setBackgroundResource
        row.background_color = self
            .read_stored_instance_field(row_view, &view_background_field())
            .and_then(|drawable| {
                if let Some(DexValue::Int(color)) =
                    self.read_stored_instance_field(&drawable, &color_drawable_color_field())
                {
                    return Some(color as u32);
                }
                let resource_id = drawable_resource_id_from_value(&drawable)?;
                crate::android_framework::color_resource(resource_id)
            });
        let Some(events) = self.layout_xml_events(item_layout_id)? else {
            return Ok(row);
        };

        for event in events {
            let crate::binary_xml::XmlEvent::Start(element) = event else {
                continue;
            };
            let Some(view_id) = xml_element_view_id(&element) else {
                continue;
            };
            let Some(child) = self.registered_view_for_receiver(row_view, view_id) else {
                continue;
            };

            if let Some(value) = self.read_stored_instance_field(&child, &text_view_text_field()) {
                if let Some(text) = self.char_sequence_text(&value) {
                    row.texts.push(DexViewText { view_id, text });
                }
            }
            if let Some(value) =
                self.read_stored_instance_field(&child, &image_view_drawable_field())
            {
                if let Some(drawable_resource_id) = self.image_view_drawable_resource_id(&value) {
                    row.images.push(DexViewImage {
                        view_id,
                        drawable_resource_id,
                    });
                }
            }
            if let Some(DexValue::Int(visibility)) =
                self.read_stored_instance_field(&child, &view_visibility_field())
            {
                row.visibilities.push(DexViewVisibility {
                    view_id,
                    visibility,
                });
            }
        }

        Ok(row)
    }

    // cite: frameworks-base BitmapFactory.java#decodeResource
    // cite: frameworks-base BitmapDrawable.java#BitmapDrawable
    pub(crate) fn image_view_drawable_resource_id(&self, value: &DexValue) -> Option<u32> {
        match value {
            DexValue::Reference(_) => drawable_resource_id_from_value(value),
            DexValue::Object(_) => {
                match self.read_stored_instance_field(value, &bitmap_drawable_resource_id_field()) {
                    Some(DexValue::Int(resource_id)) => u32::try_from(resource_id).ok(),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn register_adapter_item_click(
        &self,
        list_view: &DexValue,
        adapter_view_id: i32,
        position: i32,
    ) -> i32 {
        let click_id = self
            .framework()
            .view
            .borrow_mut()
            .allocate_adapter_item_click_id();
        self.framework()
            .view
            .borrow_mut()
            .adapter_item_clicks
            .insert(
                click_id,
                AdapterItemClick {
                    list_view: list_view.clone(),
                    position,
                    adapter_view_id,
                },
            );
        click_id
    }

    pub(crate) fn clear_adapter_item_clicks(&self, adapter_view_id: i32) {
        self.framework()
            .view
            .borrow_mut()
            .adapter_item_clicks
            .retain(|_, item| item.adapter_view_id != adapter_view_id);
    }

    pub(crate) fn adapter_item_click(&self, view_id: i32) -> Option<(DexValue, i32)> {
        self.framework()
            .view
            .borrow()
            .adapter_item_clicks
            .get(&view_id)
            .map(|item| (item.list_view.clone(), item.position))
    }

    pub(crate) fn store_adapter_rows(&self, rows: DexAdapterRows) {
        self.framework()
            .view
            .borrow_mut()
            .adapter_rows
            .insert(rows.adapter_view_id, rows);
    }

    pub(crate) fn clear_adapter_rows(&self, adapter_view_id: i32) {
        self.framework()
            .view
            .borrow_mut()
            .adapter_rows
            .remove(&adapter_view_id);
    }

    #[cfg(test)]
    pub(crate) fn write_activity_receiver(&self, receiver: DexValue) {
        self.framework().app.borrow_mut().activity_receiver = Some(receiver);
    }

    pub(crate) fn write_declared_on_click_handler(
        &self,
        view_id: i32,
        method_name: &str,
    ) -> Result<()> {
        if view_id <= 0 {
            return Err(FenestraError::new(format!(
                "XML onClick handler requires a positive Android view ID\nview id: {view_id}"
            )));
        }

        if method_name.is_empty() {
            return Err(FenestraError::new(
                "XML onClick handler method name is empty",
            ));
        }

        let view_key = map_identity_key(&self.canonical_view_for_id(view_id));
        self.framework()
            .view
            .borrow_mut()
            .view_declared_on_click_handlers
            .insert(view_key, method_name.to_owned());

        Ok(())
    }

    pub(crate) fn canonical_view_for_id(&self, view_id: i32) -> DexValue {
        self.active_registered_view_by_id(view_id)
            .unwrap_or_else(|| view_reference(view_id))
    }

    pub(crate) fn write_view_text(&self, view_id: i32, text: &str) -> Result<()> {
        if view_id <= 0 {
            return Err(FenestraError::new(format!(
                "TextView text requires a positive Android view ID\nview id: {view_id}"
            )));
        }

        let view = self.canonical_view_for_id(view_id);
        if let Some(existing) = self.read_stored_instance_field(&view, &text_view_text_field()) {
            if value_class_descriptor(&existing) == Some("Landroid/text/SpannableStringBuilder;") {
                let key = map_identity_key(&existing);
                self.framework()
                    .text
                    .borrow_mut()
                    .string_values
                    .insert(key, text.to_owned());
                return Ok(());
            }
        }
        if !self.write_stored_instance_field(
            &view,
            &text_view_text_field(),
            DexValue::String(std::rc::Rc::from(text.to_owned())),
        ) {
            return Err(FenestraError::new(format!(
                "failed to store TextView text\nview id: {view_id}"
            )));
        }

        Ok(())
    }

    pub(crate) fn write_view_visibility_value(&self, view_id: i32, visibility: i32) -> Result<()> {
        if view_id <= 0 {
            return Err(FenestraError::new(format!(
                "View visibility requires a positive Android view ID\nview id: {view_id}"
            )));
        }

        if !matches!(visibility, 0 | 4 | 8) {
            return Err(FenestraError::new(format!(
                "View visibility must be one of Android VISIBLE(0), INVISIBLE(4), or GONE(8)\nview id: {view_id}\nvisibility: {visibility}"
            )));
        }

        let view = self.canonical_view_for_id(view_id);
        if !self.write_stored_instance_field(
            &view,
            &view_visibility_field(),
            DexValue::Int(visibility),
        ) {
            return Err(FenestraError::new(format!(
                "failed to store View visibility\nview id: {view_id}"
            )));
        }

        Ok(())
    }

    pub(crate) fn view_text(&self, view_id: i32) -> Result<Option<String>> {
        if view_id <= 0 {
            return Err(FenestraError::new(format!(
                "TextView text lookup requires a positive Android view ID\nview id: {view_id}"
            )));
        }

        let value = self
            .read_stored_instance_field(
                &self.canonical_view_for_id(view_id),
                &text_view_text_field(),
            )
            .or_else(|| {
                self.read_stored_instance_field(&view_reference(view_id), &text_view_text_field())
            });
        let Some(value) = value else {
            return Ok(None);
        };

        if let Some(text) = self.char_sequence_text(&value) {
            return Ok(Some(text));
        }

        Err(FenestraError::new(format!(
            "stored TextView text is not a string\nview id: {view_id}\nvalue: {value}"
        )))
    }
}

pub(crate) fn dialog_context_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mContext".to_owned(),
    }
}

pub(crate) fn dialog_theme_resource_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mThemeResource".to_owned(),
    }
}

pub(crate) fn dialog_cancelable_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "cancelable".to_owned(),
    }
}

fn dialog_canceled_on_touch_outside_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "canceledOnTouchOutside".to_owned(),
    }
}

fn dialog_on_cancel_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/content/DialogInterface$OnCancelListener;".to_owned(),
        name: "onCancelListener".to_owned(),
    }
}

fn dialog_on_dismiss_listener_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/content/DialogInterface$OnDismissListener;".to_owned(),
        name: "onDismissListener".to_owned(),
    }
}

// cite: frameworks-base ActivityInfo.java#screenOrientation
fn activity_requested_orientation_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Activity;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "requestedOrientation".to_owned(),
    }
}

fn dialog_showing_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "showing".to_owned(),
    }
}

fn dialog_content_view_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/view/View;".to_owned(),
        name: "aesopfenestraContentView".to_owned(),
    }
}

fn dialog_window_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/app/Dialog;".to_owned(),
        type_descriptor: "Landroid/view/Window;".to_owned(),
        name: "mWindow".to_owned(),
    }
}

fn dialog_window_reference(dialog: &DexValue) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/view/Window;:dialog:{}",
        map_identity_key(dialog)
    )))
}

fn runtime_dialog_overlay_from_graph(
    runtime: &dyn FrameworkVm,
    dialog: &DexValue,
) -> RuntimeDialogOverlay {
    let dialog_key = map_identity_key(dialog);
    // cite: androidx AlertDialog.java#mAlert
    // cite: androidx AlertController.java#mTitle, mMessage, mButtonPositiveText, mButtonNegativeText, mButtonNeutralText, mButtonPositiveMessage, mButtonNegativeMessage, mButtonNeutralMessage
    if let Some(alert_overlay) = alert_controller_dialog_overlay(runtime, dialog, &dialog_key) {
        return alert_overlay;
    }
    let object_keys = dialog_reachable_object_keys(runtime, &dialog_key);
    let state_keys = dialog_state_object_keys(runtime, &object_keys);
    let text_values = dialog_text_values(runtime, &state_keys);
    let content_layouts = dialog_content_layouts(runtime, &dialog_key, &state_keys);
    let has_real_dialog_buttons =
        !content_layouts.is_empty() && dialog_has_real_action_buttons(runtime, &dialog_key);
    let title = if has_real_dialog_buttons {
        None
    } else {
        dialog_title(&text_values)
    };
    let buttons = if has_real_dialog_buttons {
        Vec::new()
    } else {
        dialog_buttons(&text_values, title.as_deref())
    };

    RuntimeDialogOverlay {
        dialog_key,
        title,
        content_layouts,
        items: Vec::new(),
        buttons,
        input_value: None,
    }
}

// cite: androidx AlertDialog.java#mAlert
// cite: androidx AlertController.java#mTitle, mMessage, mButtonPositiveText, mButtonNegativeText, mButtonNeutralText, mButtonPositiveMessage, mButtonNegativeMessage, mButtonNeutralMessage
fn alert_controller_dialog_overlay(
    runtime: &dyn FrameworkVm,
    dialog: &DexValue,
    dialog_key: &str,
) -> Option<RuntimeDialogOverlay> {
    let dialog_fields = runtime.raw_fields_of_owner(dialog_key)?;
    let alert_controller = dialog_fields.iter().find_map(|(field, value)| {
        if field.ends_with(".mAlert:Landroidx/appcompat/app/AlertController;")
            || field.ends_with(".mAlert:Lcom/android/internal/app/AlertController;")
        {
            dialog_reachable_object_key(value)
        } else {
            None
        }
    })?;
    let controller_fields = runtime.raw_fields_of_owner(&alert_controller)?;
    let find_text = |suffix: &str| -> Option<String> {
        controller_fields.iter().find_map(|(field, value)| {
            if field.ends_with(suffix) {
                runtime_char_sequence_text(runtime, value)
                    .map(|text| text.trim().to_owned())
                    .filter(|text| !text.is_empty())
            } else {
                None
            }
        })
    };
    let find_button_listener = |suffix: &str| -> Option<DexValue> {
        let msg = controller_fields.iter().find_map(|(field, value)| {
            if field.ends_with(suffix) && dex_value_is_object_like(value) {
                Some(value.clone())
            } else {
                None
            }
        })?;
        let msg_key = map_identity_key(&msg);
        let msg_fields = runtime.raw_fields_of_owner(&msg_key)?;
        msg_fields.iter().find_map(|(field, value)| {
            if field.ends_with(".obj:Ljava/lang/Object;") && dex_value_is_object_like(value) {
                Some(value.clone())
            } else {
                None
            }
        })
    };

    let title = find_text(".mTitle:Ljava/lang/CharSequence;");
    let message = find_text(".mMessage:Ljava/lang/CharSequence;");
    let mut items = Vec::new();
    if let Some(message) = message {
        items.push(RuntimeDialogItem {
            text: message,
            selected: false,
            enabled: false,
            action: RuntimeDialogItemAction::None,
        });
    }
    let field_value = |suffix: &str| {
        controller_fields.iter().find_map(|(field, value)| {
            (field.ends_with(suffix) && dex_value_is_object_like(value)).then(|| value.clone())
        })
    };
    // cite: frameworks-base AlertController.java#createListView
    if let (Some(adapter), Some(listener)) = (
        field_value(".mAdapter:Landroid/widget/ListAdapter;"),
        field_value(".mOnClickListener:Landroid/content/DialogInterface$OnClickListener;"),
    ) {
        let count = runtime.spinner_item_count(&adapter, 0).ok()?;
        for which in 0..count {
            let item = runtime.spinner_item(&adapter, which, 0).ok()?;
            let text = match runtime_char_sequence_text(runtime, &item) {
                Some(text) => text,
                None => runtime.string_value_of_object(&item, 0).ok()?,
            };
            items.push(RuntimeDialogItem {
                text,
                selected: false,
                enabled: true,
                action: RuntimeDialogItemAction::DialogInterfaceClick {
                    dialog: dialog.clone(),
                    listener: listener.clone(),
                    which,
                },
            });
        }
    }
    let mut buttons = Vec::new();
    for (text_suffix, msg_suffix, which) in [
        (
            ".mButtonNeutralText:Ljava/lang/CharSequence;",
            ".mButtonNeutralMessage:Landroid/os/Message;",
            -3,
        ),
        (
            ".mButtonNegativeText:Ljava/lang/CharSequence;",
            ".mButtonNegativeMessage:Landroid/os/Message;",
            -2,
        ),
        (
            ".mButtonPositiveText:Ljava/lang/CharSequence;",
            ".mButtonPositiveMessage:Landroid/os/Message;",
            -1,
        ),
    ] {
        if let Some(text) = find_text(text_suffix) {
            let action = match find_button_listener(msg_suffix) {
                Some(listener) => RuntimeDialogButtonAction::DialogInterfaceClick {
                    dialog: dialog.clone(),
                    listener,
                    which,
                },
                None => RuntimeDialogButtonAction::Dismiss,
            };
            buttons.push(RuntimeDialogButton {
                text,
                enabled: true,
                action,
            });
        }
    }

    if title.is_none() && items.is_empty() && buttons.is_empty() {
        return None;
    }

    Some(RuntimeDialogOverlay {
        dialog_key: dialog_key.to_owned(),
        title,
        content_layouts: dialog_content_layouts(runtime, dialog_key, &BTreeSet::new()),
        items,
        buttons,
        input_value: None,
    })
}

fn dialog_reachable_object_keys(runtime: &dyn FrameworkVm, start_key: &str) -> BTreeSet<String> {
    const MAX_DIALOG_GRAPH_DEPTH: usize = 2;

    let mut visited = BTreeSet::new();
    let mut pending = VecDeque::new();
    visited.insert(start_key.to_owned());
    pending.push_back((start_key.to_owned(), 0));

    while let Some((owner_key, depth)) = pending.pop_front() {
        if depth >= MAX_DIALOG_GRAPH_DEPTH {
            continue;
        }

        let Some(fields) = runtime.raw_fields_of_owner(&owner_key) else {
            continue;
        };
        for (field, value) in fields {
            let field = field.as_str();
            // cite: frameworks-base Dialog.java#mContext, mOwnerActivity
            // cite: frameworks-base ContextWrapper.java#mBase
            if dialog_graph_context_edge(field) {
                continue;
            }

            let Some(value_key) = dialog_reachable_object_key(&value) else {
                continue;
            };
            if !visited.insert(value_key.clone()) {
                continue;
            }

            pending.push_back((value_key, depth + 1));
        }
    }

    // cite: frameworks-base Dialog.java#setContentView
    // cite: frameworks-base ViewGroup.java#addView
    if let Some(content_view) =
        runtime.get_raw_field(start_key, &dialog_content_view_field().display_signature())
    {
        if let Some(content_view_key) = dialog_reachable_object_key(&content_view) {
            visited.insert(content_view_key.clone());
            pending.push_back((content_view_key, 0));

            let view = runtime.framework().view.borrow();
            while let Some((owner_key, _)) = pending.pop_front() {
                let Some(children) = view.view_group_children.get(&owner_key) else {
                    continue;
                };

                for child in children {
                    let Some(child_key) = dialog_reachable_object_key(child) else {
                        continue;
                    };
                    if !visited.insert(child_key.clone()) {
                        continue;
                    }

                    pending.push_back((child_key, 0));
                }
            }
        }
    }

    visited
}

fn dialog_graph_context_edge(field: &str) -> bool {
    field.ends_with(".mContext:Landroid/content/Context;")
        || field == "Landroid/content/ContextWrapper;.mBase:Landroid/content/Context;"
        || field == "Landroid/app/Dialog;.mOwnerActivity:Landroid/app/Activity;"
}

fn dialog_state_object_keys(
    runtime: &dyn FrameworkVm,
    object_keys: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut state_keys = BTreeSet::new();

    for owner_key in object_keys {
        let Some(fields) = runtime.raw_fields_of_owner(owner_key) else {
            continue;
        };
        if fields
            .iter()
            .any(|(field, value)| dialog_text_field(field) || layout_id_from_value(value).is_some())
        {
            state_keys.insert(owner_key.clone());
        }
    }

    state_keys
}

fn dialog_reachable_object_key(value: &DexValue) -> Option<String> {
    match value {
        DexValue::Object(_) => Some(map_identity_key(value)),
        DexValue::Reference(_)
        | DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

fn dialog_text_values(runtime: &dyn FrameworkVm, object_keys: &BTreeSet<String>) -> Vec<String> {
    let mut values = Vec::new();

    for owner_key in object_keys {
        let Some(fields) = runtime.raw_fields_of_owner(owner_key) else {
            continue;
        };
        for (field, value) in fields.iter() {
            if !dialog_text_field(field) {
                continue;
            }

            let Some(text) = runtime_char_sequence_text(runtime, value) else {
                continue;
            };
            let text = text.trim();
            if text.is_empty()
                || !dialog_text_is_meaningful(text)
                || values.iter().any(|existing| existing == text)
            {
                continue;
            }

            values.push(text.to_owned());
        }
    }

    values.sort();
    values
}

fn dialog_text_field(field: &str) -> bool {
    field.ends_with(":Ljava/lang/CharSequence;") || field.ends_with(":Ljava/lang/String;")
}

fn dialog_text_is_meaningful(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

fn dialog_title(values: &[String]) -> Option<String> {
    values
        .iter()
        .find(|value| !dialog_button_like(value))
        .or_else(|| values.first())
        .cloned()
}

fn dialog_buttons(values: &[String], title: Option<&str>) -> Vec<RuntimeDialogButton> {
    values
        .iter()
        .filter(|value| Some(value.as_str()) != title)
        .filter(|value| dialog_button_like(value) || value.chars().count() <= 24)
        .map(|value| RuntimeDialogButton {
            text: value.clone(),
            enabled: true,
            action: RuntimeDialogButtonAction::Dismiss,
        })
        .collect()
}

fn dialog_button_like(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "ok" | "close" | "cancel" | "dismiss" | "yes" | "no"
    )
}

// cite: frameworks-base AlertController.java#setupButtons
fn dialog_has_real_action_buttons(runtime: &dyn FrameworkVm, dialog_key: &str) -> bool {
    const ANDROID_BUTTON1_ID: i32 = 0x0102_0019;
    const ANDROID_BUTTON2_ID: i32 = 0x0102_001a;
    const ANDROID_BUTTON3_ID: i32 = 0x0102_001b;
    let decor = dialog_decor_view_reference(dialog_key);
    [ANDROID_BUTTON1_ID, ANDROID_BUTTON2_ID, ANDROID_BUTTON3_ID]
        .into_iter()
        .any(|id| runtime.find_view_in_subtree(&decor, id, 0).is_some())
}

fn dialog_content_layouts(
    runtime: &dyn FrameworkVm,
    dialog_key: &str,
    object_keys: &BTreeSet<String>,
) -> Vec<i32> {
    let initial_layouts = active_activity_initial_inflated_layouts(runtime);
    let decor = dialog_decor_view_reference(dialog_key);
    if let Some(content_root) = runtime.find_view_in_subtree(&decor, ANDROID_CONTENT_VIEW_ID, 0) {
        let direct_children = runtime
            .framework()
            .view
            .borrow()
            .view_group_children
            .get(&map_identity_key(&content_root))
            .cloned()
            .unwrap_or_default();
        let mut direct_layouts = BTreeSet::new();
        for child in direct_children {
            if let Some(layout_id) = layout_root_id_from_identity_key(&map_identity_key(&child)) {
                if !initial_layouts.contains(&layout_id) {
                    direct_layouts.insert(layout_id);
                }
            }
        }
        if !direct_layouts.is_empty() {
            return direct_layouts.into_iter().collect();
        }
    }

    let mut root_layout_ids = BTreeSet::new();
    let mut fallback_layout_ids = BTreeSet::new();

    for key in object_keys {
        if let Some(layout_id) = layout_root_id_from_identity_key(key) {
            root_layout_ids.insert(layout_id);
        } else if let Some(layout_id) = layout_id_from_identity_key(key) {
            fallback_layout_ids.insert(layout_id);
        }
    }

    for owner_key in object_keys {
        let Some(fields) = runtime.raw_fields_of_owner(owner_key) else {
            continue;
        };
        for (_field, value) in fields.iter() {
            if let DexValue::Reference(reference) = value {
                if !reference.contains("/id/") {
                    if let Some(layout_id) = layout_id_from_reference(reference) {
                        root_layout_ids.insert(layout_id);
                    }
                } else if let Some(layout_id) = layout_id_from_reference(reference) {
                    fallback_layout_ids.insert(layout_id);
                }
            }
        }
    }

    for layout_id in &initial_layouts {
        root_layout_ids.remove(layout_id);
        fallback_layout_ids.remove(layout_id);
    }

    let layout_ids = if !root_layout_ids.is_empty() {
        root_layout_ids
    } else {
        fallback_layout_ids
    };

    layout_ids.into_iter().collect()
}

fn active_activity_initial_inflated_layouts(runtime: &dyn FrameworkVm) -> BTreeSet<i32> {
    let app = runtime.framework().app.borrow();
    let Some(activity) = app.activity_stack.last() else {
        return BTreeSet::new();
    };

    app.inflated_layouts[activity.inflated_layout_start..activity.initial_inflated_layout_end]
        .iter()
        .copied()
        .collect()
}

fn layout_id_from_value(value: &DexValue) -> Option<i32> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    layout_id_from_reference(reference)
}

pub(crate) fn layout_root_id_from_identity_key(key: &str) -> Option<i32> {
    let reference = key.strip_prefix("reference:")?;
    if reference.contains("/id/") {
        return None;
    }
    layout_id_from_reference(reference)
}

fn layout_id_from_identity_key(key: &str) -> Option<i32> {
    let reference = key.strip_prefix("reference:")?;
    layout_id_from_reference(reference)
}

fn layout_id_from_reference(reference: &str) -> Option<i32> {
    let marker = ":layout/";
    let start = reference.find(marker)? + marker.len();
    let rest = &reference[start..];
    let mut chars = rest.chars();
    let mut token = String::new();
    if let Some(first) = chars.next() {
        if first == '-' || first.is_ascii_digit() {
            token.push(first);
            token.extend(chars.take_while(|value| value.is_ascii_digit()));
        }
    }

    if token.is_empty() || token == "-" {
        return None;
    }

    token.parse().ok()
}

fn preference_snapshot_from_runtime(
    program: &dyn FrameworkVm,
    runtime: &dyn FrameworkVm,
    min_object_id: u64,
    excluded_ranges: &[(u64, u64)],
    depth: usize,
) -> Result<Vec<DexPreferenceSnapshot>> {
    let group_children = preference_group_children(runtime, min_object_id, excluded_ranges, depth)?;
    if group_children.is_empty() {
        return Ok(Vec::new());
    }

    let child_group_keys = preference_child_group_keys(&group_children);
    let mut root_group_keys = group_children
        .keys()
        .filter(|key| !child_group_keys.contains(*key))
        .cloned()
        .collect::<Vec<_>>();
    root_group_keys.sort_by_key(|key| object_identity_sort_key(key));

    let mut snapshot = Vec::new();
    let mut visited_groups = HashSet::new();
    let mut visited_preferences = HashSet::new();

    for root_group_key in root_group_keys {
        append_preference_group_snapshot(
            program,
            runtime,
            &group_children,
            &root_group_key,
            min_object_id,
            excluded_ranges,
            0,
            &mut visited_groups,
            &mut visited_preferences,
            &mut snapshot,
        );
    }

    Ok(snapshot)
}

// cite: androidx PreferenceGroup.java#mPreferences
const PREFERENCE_GROUP_CANONICAL_FIELDS: &[&str] = &[
    "Landroidx/preference/PreferenceGroup;.mPreferences:Ljava/util/List;",
    "Landroid/support/v7/preference/PreferenceGroup;.mPreferences:Ljava/util/List;",
    "Landroidx/preference/PreferenceGroup;.N:Ljava/util/ArrayList;",
];

fn preference_group_children(
    runtime: &dyn FrameworkVm,
    min_object_id: u64,
    excluded_ranges: &[(u64, u64)],
    depth: usize,
) -> Result<HashMap<String, Vec<DexValue>>> {
    let mut groups = HashMap::new();
    for (owner_key, list) in preference_group_lists(runtime, min_object_id, excluded_ranges) {
        let children = runtime
            .java_collection_values(&list, depth)?
            .map_err(|thrown| FenestraError::new(format!("preference group list {thrown}")))?;
        groups.insert(owner_key, children);
    }

    Ok(groups)
}

// cite: androidx PreferenceGroup.java#mPreferences
fn preference_group_lists(
    runtime: &dyn FrameworkVm,
    min_object_id: u64,
    excluded_ranges: &[(u64, u64)],
) -> Vec<(String, DexValue)> {
    let mut lists = Vec::new();

    for (owner_key, object_fields) in
        runtime.snapshot_owners_with_any_field(PREFERENCE_GROUP_CANONICAL_FIELDS)
    {
        if !identity_key_is_in_active_object_scope(&owner_key, min_object_id, excluded_ranges) {
            continue;
        }
        let Some(value) = PREFERENCE_GROUP_CANONICAL_FIELDS.iter().find_map(|field| {
            object_fields
                .iter()
                .find(|(sig, _)| sig == field)
                .map(|(_, val)| val.clone())
        }) else {
            continue;
        };

        if runtime.value_matches_type(&value, "Ljava/util/List;") {
            lists.push((owner_key, value));
        }
    }

    lists
}

fn preference_child_group_keys(groups: &HashMap<String, Vec<DexValue>>) -> HashSet<String> {
    let mut child_group_keys = HashSet::new();

    for children in groups.values() {
        for child in children {
            let child_key = map_identity_key(child);
            if groups.contains_key(&child_key) {
                child_group_keys.insert(child_key);
            }
        }
    }

    child_group_keys
}

#[allow(clippy::too_many_arguments)]
fn append_preference_group_snapshot(
    program: &dyn FrameworkVm,
    runtime: &dyn FrameworkVm,
    group_children: &HashMap<String, Vec<DexValue>>,
    group_key: &str,
    min_object_id: u64,
    excluded_ranges: &[(u64, u64)],
    depth: usize,
    visited_groups: &mut HashSet<String>,
    visited_preferences: &mut HashSet<String>,
    snapshot: &mut Vec<DexPreferenceSnapshot>,
) {
    if !visited_groups.insert(group_key.to_owned()) {
        return;
    }

    let Some(children) = group_children.get(group_key) else {
        return;
    };

    for child in children {
        append_preference_snapshot(
            program,
            runtime,
            group_children,
            child,
            min_object_id,
            excluded_ranges,
            depth,
            visited_groups,
            visited_preferences,
            snapshot,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn append_preference_snapshot(
    program: &dyn FrameworkVm,
    runtime: &dyn FrameworkVm,
    group_children: &HashMap<String, Vec<DexValue>>,
    preference: &DexValue,
    min_object_id: u64,
    excluded_ranges: &[(u64, u64)],
    depth: usize,
    visited_groups: &mut HashSet<String>,
    visited_preferences: &mut HashSet<String>,
    snapshot: &mut Vec<DexPreferenceSnapshot>,
) {
    let preference_key = map_identity_key(preference);
    if !identity_key_is_in_active_object_scope(&preference_key, min_object_id, excluded_ranges) {
        return;
    }
    if !visited_preferences.insert(preference_key.clone()) {
        return;
    }

    if let Some(item) =
        preference_snapshot_item(program, runtime, preference, &preference_key, depth)
    {
        snapshot.push(item);
    }

    if group_children.contains_key(&preference_key) {
        append_preference_group_snapshot(
            program,
            runtime,
            group_children,
            &preference_key,
            min_object_id,
            excluded_ranges,
            depth + 1,
            visited_groups,
            visited_preferences,
            snapshot,
        );
    }
}

// cite: androidx Preference.java#mTitle, mSummary, mKey, mIcon, mIconResId, mClickListener
const PREFERENCE_TITLE_FIELDS: &[&str] = &[
    "Landroidx/preference/Preference;.mTitle:Ljava/lang/CharSequence;",
    "Landroid/support/v7/preference/Preference;.mTitle:Ljava/lang/CharSequence;",
    "Landroidx/preference/Preference;.g:Ljava/lang/CharSequence;",
];
const PREFERENCE_SUMMARY_FIELDS: &[&str] = &[
    "Landroidx/preference/Preference;.mSummary:Ljava/lang/CharSequence;",
    "Landroid/support/v7/preference/Preference;.mSummary:Ljava/lang/CharSequence;",
    "Landroidx/preference/Preference;.h:Ljava/lang/CharSequence;",
];
const PREFERENCE_KEY_FIELDS: &[&str] = &[
    "Landroidx/preference/Preference;.mKey:Ljava/lang/String;",
    "Landroid/support/v7/preference/Preference;.mKey:Ljava/lang/String;",
    "Landroidx/preference/Preference;.k:Ljava/lang/String;",
];
const PREFERENCE_ICON_FIELDS: &[&str] = &[
    "Landroidx/preference/Preference;.mIcon:Landroid/graphics/drawable/Drawable;",
    "Landroid/support/v7/preference/Preference;.mIcon:Landroid/graphics/drawable/Drawable;",
    "Landroidx/preference/Preference;.j:Landroid/graphics/drawable/Drawable;",
];
const PREFERENCE_ICON_RES_ID_FIELDS: &[&str] = &[
    "Landroidx/preference/Preference;.mIconResId:I",
    "Landroid/support/v7/preference/Preference;.mIconResId:I",
    "Landroidx/preference/Preference;.i:I",
];
const PREFERENCE_CLICK_LISTENER_FIELDS: &[&str] = &[
    "Landroidx/preference/Preference;.mClickListener:Landroid/view/View$OnClickListener;",
    "Landroid/support/v7/preference/Preference;.mClickListener:Landroid/view/View$OnClickListener;",
];

// cite: androidx TwoStatePreference.java#mChecked
const TWO_STATE_PREFERENCE_CHECKED_FIELDS: &[&str] = &[
    "Landroidx/preference/TwoStatePreference;.mChecked:Z",
    "Landroid/support/v7/preference/TwoStatePreference;.mChecked:Z",
    "Landroidx/preference/TwoStatePreference;.M:Z",
];

// cite: androidx ListPreference.java#mEntries, mEntryValues, mValue
const LIST_PREFERENCE_ENTRIES_FIELDS: &[&str] = &[
    "Landroidx/preference/ListPreference;.mEntries:[Ljava/lang/CharSequence;",
    "Landroid/support/v7/preference/ListPreference;.mEntries:[Ljava/lang/CharSequence;",
    "Landroidx/preference/ListPreference;.S:[Ljava/lang/CharSequence;",
];
const LIST_PREFERENCE_ENTRY_VALUES_FIELDS: &[&str] = &[
    "Landroidx/preference/ListPreference;.mEntryValues:[Ljava/lang/CharSequence;",
    "Landroid/support/v7/preference/ListPreference;.mEntryValues:[Ljava/lang/CharSequence;",
    "Landroidx/preference/ListPreference;.T:[Ljava/lang/CharSequence;",
];
const LIST_PREFERENCE_VALUE_FIELDS: &[&str] = &[
    "Landroidx/preference/ListPreference;.mValue:Ljava/lang/String;",
    "Landroid/support/v7/preference/ListPreference;.mValue:Ljava/lang/String;",
    "Landroidx/preference/ListPreference;.U:Ljava/lang/String;",
];

// cite: androidx EditTextPreference.java#mText
const EDIT_TEXT_PREFERENCE_TEXT_FIELDS: &[&str] = &[
    "Landroidx/preference/EditTextPreference;.mText:Ljava/lang/String;",
    "Landroid/support/v7/preference/EditTextPreference;.mText:Ljava/lang/String;",
];

fn preference_title_and_summary(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
) -> Option<(String, Option<String>)> {
    let title = preference_field_text(runtime, owner_key, PREFERENCE_TITLE_FIELDS)?;
    let summary = preference_field_text(runtime, owner_key, PREFERENCE_SUMMARY_FIELDS)
        .filter(|summary| summary != &title);
    Some((title, summary))
}

fn preference_key_field(runtime: &dyn FrameworkVm, owner_key: &str) -> Option<String> {
    preference_field_string(runtime, owner_key, PREFERENCE_KEY_FIELDS)
}

fn preference_click_listener(runtime: &dyn FrameworkVm, owner_key: &str) -> Option<DexValue> {
    preference_field_value(runtime, owner_key, PREFERENCE_CLICK_LISTENER_FIELDS)
        .filter(|listener| !matches!(listener, DexValue::Null))
}

fn two_state_preference_checked(runtime: &dyn FrameworkVm, owner_key: &str) -> bool {
    preference_bool_field(runtime, owner_key, TWO_STATE_PREFERENCE_CHECKED_FIELDS).unwrap_or(false)
}

fn char_sequence_array_values(runtime: &dyn FrameworkVm, value: &DexValue) -> Vec<String> {
    let Some(dex_values) = runtime.array_to_vec(value) else {
        return Vec::new();
    };
    dex_values
        .iter()
        .filter_map(|item| runtime_char_sequence_text(runtime, item))
        .collect()
}

fn list_preference_entries_and_values(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
) -> (Vec<String>, Vec<String>, Option<String>) {
    let entries = preference_string_array_field(runtime, owner_key, LIST_PREFERENCE_ENTRIES_FIELDS);
    let entry_values =
        preference_string_array_field(runtime, owner_key, LIST_PREFERENCE_ENTRY_VALUES_FIELDS);
    let current_value = preference_field_string(runtime, owner_key, LIST_PREFERENCE_VALUE_FIELDS);
    (entries, entry_values, current_value)
}

fn edit_text_preference_text(runtime: &dyn FrameworkVm, owner_key: &str) -> Option<String> {
    preference_field_string(runtime, owner_key, EDIT_TEXT_PREFERENCE_TEXT_FIELDS)
}

fn preference_snapshot_item(
    program: &dyn FrameworkVm,
    runtime: &dyn FrameworkVm,
    preference: &DexValue,
    preference_key: &str,
    depth: usize,
) -> Option<DexPreferenceSnapshot> {
    let class_descriptor = value_class_descriptor(preference)?.to_owned();
    if !class_descriptor.starts_with("Landroidx/preference/")
        && !class_descriptor.starts_with("Landroid/support/v7/preference/")
        && !program.descriptor_matches_type(&class_descriptor, "Landroidx/preference/Preference;")
        && !program.descriptor_matches_type(
            &class_descriptor,
            "Landroid/support/v7/preference/Preference;",
        )
    {
        return None;
    }

    let (title, summary) = preference_title_and_summary(runtime, preference_key)?;
    let key = preference_key_field(runtime, preference_key);
    let icon_resource_id = preference_icon_resource_id(runtime, preference_key);
    let kind = preference_kind(program, runtime, preference_key, &class_descriptor);

    Some(DexPreferenceSnapshot {
        runtime_key: preference_key.to_owned(),
        key,
        title,
        summary,
        icon_resource_id,
        class_descriptor,
        kind,
        depth,
    })
}

fn preference_kind(
    program: &dyn FrameworkVm,
    runtime: &dyn FrameworkVm,
    preference_key: &str,
    class_descriptor: &str,
) -> DexPreferenceKind {
    if program.descriptor_matches_type(class_descriptor, "Landroidx/preference/PreferenceCategory;")
        || program.descriptor_matches_type(
            class_descriptor,
            "Landroid/support/v7/preference/PreferenceCategory;",
        )
    {
        return DexPreferenceKind::Category;
    }

    if program.descriptor_matches_type(class_descriptor, "Landroidx/preference/TwoStatePreference;")
        || program.descriptor_matches_type(
            class_descriptor,
            "Landroid/support/v7/preference/TwoStatePreference;",
        )
    {
        return DexPreferenceKind::Switch {
            checked: two_state_preference_checked(runtime, preference_key),
        };
    }

    if program.descriptor_matches_type(class_descriptor, "Landroidx/preference/ListPreference;")
        || program.descriptor_matches_type(
            class_descriptor,
            "Landroid/support/v7/preference/ListPreference;",
        )
    {
        let (entries, entry_values, value) =
            list_preference_entries_and_values(runtime, preference_key);
        return DexPreferenceKind::List {
            value,
            entries,
            entry_values,
        };
    }

    DexPreferenceKind::Plain
}

fn preference_bool_field(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
    field_signatures: &[&str],
) -> Option<bool> {
    let value = preference_field_value(runtime, owner_key, field_signatures)?;
    let DexValue::Int(value) = value else {
        return None;
    };

    Some(value != 0)
}

fn preference_field_value(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
    field_signatures: &[&str],
) -> Option<DexValue> {
    field_signatures
        .iter()
        .find_map(|field_signature| runtime.get_raw_field(owner_key, field_signature))
}

fn preference_string_array_field(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
    field_signatures: &[&str],
) -> Vec<String> {
    let Some(value) = preference_field_value(runtime, owner_key, field_signatures) else {
        return Vec::new();
    };
    char_sequence_array_values(runtime, &value)
}

fn preference_icon_resource_id(runtime: &dyn FrameworkVm, owner_key: &str) -> Option<u32> {
    let drawable = preference_field_value(runtime, owner_key, PREFERENCE_ICON_FIELDS)
        .as_ref()
        .and_then(drawable_resource_id_from_value);

    if drawable.is_some() {
        return drawable;
    }

    preference_field_value(runtime, owner_key, PREFERENCE_ICON_RES_ID_FIELDS)
        .as_ref()
        .and_then(dex_int_value)
        .and_then(|resource_id| u32::try_from(resource_id).ok())
        .filter(|resource_id| *resource_id != 0)
}

fn preference_field_text(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
    field_signatures: &[&str],
) -> Option<String> {
    let value = preference_field_value(runtime, owner_key, field_signatures)?;

    runtime_char_sequence_text(runtime, &value)
}

fn preference_field_string(
    runtime: &dyn FrameworkVm,
    owner_key: &str,
    field_signatures: &[&str],
) -> Option<String> {
    let value = preference_field_value(runtime, owner_key, field_signatures)?;
    let DexValue::String(text) = value else {
        return None;
    };

    Some(text.to_string())
}

fn runtime_canvas_frame_snapshot(runtime: &dyn FrameworkVm) -> Vec<DexRuntimeCanvasFrame> {
    let mut frames = Vec::new();
    {
        // cite: frameworks-base SurfaceView.java#updateSurface
        let gles = runtime.framework().gles.borrow();
        let mut keys: Vec<&String> = gles.gl_surface_views.keys().collect();
        keys.sort();
        for key in keys {
            let Some(surface) = gles.gl_surface_views.get(key) else {
                continue;
            };
            if surface.framebuffer_width == 0 || surface.framebuffer_height == 0 {
                continue;
            }
            let left = runtime.read_view_bound(&surface.view, "left");
            let top = runtime.read_view_bound(&surface.view, "top");
            let right = runtime.read_view_bound(&surface.view, "right");
            let bottom = runtime.read_view_bound(&surface.view, "bottom");
            let laid_out_w = right.saturating_sub(left).max(0) as u32;
            let laid_out_h = bottom.saturating_sub(top).max(0) as u32;
            let (x, y, frame_w, frame_h) = if laid_out_w > 0 && laid_out_h > 0 {
                let (wx, wy) = runtime
                    .view_location_on_screen(&surface.view)
                    .unwrap_or((left, top));
                (wx, wy, laid_out_w, laid_out_h)
            } else {
                (0, 0, surface.framebuffer_width, surface.framebuffer_height)
            };
            let op = if let Some(generation) = surface.direct_gpu_generation {
                DexRuntimeCanvasOp::DirectGpuTexture {
                    left: 0.0,
                    top: 0.0,
                    right: frame_w as f32,
                    bottom: frame_h as f32,
                    width: surface.framebuffer_width,
                    height: surface.framebuffer_height,
                    generation,
                }
            } else if let Some(rgba) = surface.framebuffer_rgba.clone() {
                DexRuntimeCanvasOp::RgbaImage {
                    left: 0.0,
                    top: 0.0,
                    right: frame_w as f32,
                    bottom: frame_h as f32,
                    width: surface.framebuffer_width,
                    height: surface.framebuffer_height,
                    rgba,
                }
            } else {
                continue;
            };
            let class_descriptor = value_class_descriptor(&surface.view)
                .unwrap_or("Landroid/opengl/GLSurfaceView;")
                .to_owned();
            frames.push(DexRuntimeCanvasFrame {
                root_view_key: key.clone(),
                class_descriptor,
                x,
                y,
                width: frame_w,
                height: frame_h,
                ops: vec![op],
            });
        }
        for (key, layer) in &gles.video_layers {
            let (Some(shown), Some(holder)) = (&layer.shown, gles.surface_holders.get(key)) else {
                continue;
            };
            if !runtime.view_value_is_shown(&holder.view) {
                continue;
            }
            let bound = |side: &str| runtime.read_view_bound(&holder.view, side);
            let width = bound("right").saturating_sub(bound("left")).max(0) as u32;
            let height = bound("bottom").saturating_sub(bound("top")).max(0) as u32;
            let (x, y) = runtime
                .view_location_on_screen(&holder.view)
                .unwrap_or((bound("left"), bound("top")));
            frames.push(DexRuntimeCanvasFrame {
                root_view_key: key.clone(),
                class_descriptor: value_class_descriptor(&holder.view)
                    .unwrap_or("Landroid/view/SurfaceView;")
                    .to_owned(),
                x,
                y,
                width,
                height,
                ops: vec![DexRuntimeCanvasOp::Video {
                    left: 0.0,
                    top: 0.0,
                    right: width as f32,
                    bottom: height as f32,
                    video: shown.clone(),
                }],
            });
        }
    }

    let active_root_keys: Option<HashSet<String>> = {
        let app = runtime.framework().app.borrow();
        app.activity_stack.last().map(|activity| {
            let view = runtime.framework().view.borrow();
            let start = activity
                .runtime_view_root_start
                .min(view.runtime_view_roots.len());
            let mut keys: HashSet<String> = view.runtime_view_roots[start..]
                .iter()
                .map(|root| root.view_key.clone())
                .collect();
            let active_owner = map_identity_key(&activity.receiver);
            for root_key in runtime
                .framework()
                .window
                .borrow()
                .root_view_keys_for_owner(&active_owner)
            {
                keys.insert(root_key);
            }
            keys
        })
    };

    let graphics = runtime.framework().graphics.borrow();
    for frame in &graphics.runtime_canvas_frames {
        if let Some(ref allowed) = active_root_keys {
            if !allowed.contains(&frame.root_view_key) {
                continue;
            }
        }
        frames.push(DexRuntimeCanvasFrame {
            root_view_key: frame.root_view_key.clone(),
            class_descriptor: frame.class_descriptor.clone(),
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height,
            ops: runtime_canvas_ops_snapshot(runtime, &graphics, &frame.canvas_key),
        });
    }
    frames
}

fn runtime_canvas_ops_snapshot(
    runtime: &dyn FrameworkVm,
    graphics: &GraphicsState,
    canvas_key: &str,
) -> Vec<DexRuntimeCanvasOp> {
    let Some(ops) = graphics.canvas_draw_ops.get(canvas_key) else {
        return Vec::new();
    };

    print_runtime_canvas_raw_op_summary_if_requested(ops);
    runtime_canvas_ops_from_slice(runtime, graphics, ops, 0)
}

fn print_runtime_canvas_raw_op_summary_if_requested(ops: &[CanvasDrawOp]) {
    static RAW_OP_SUMMARY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*RAW_OP_SUMMARY
        .get_or_init(|| env::var_os("AESOP_FENESTRA_RUNTIME_CANVAS_RAW_OP_SUMMARY").is_some())
    {
        return;
    }

    let mut summary = RuntimeCanvasRawOpSummary::default();
    summary.record_ops(ops);
    eprintln!(
        "Runtime canvas raw ops: total:{} save:{} restore:{} translate:{} scale:{} concat_matrix:{} clip_rect:{} clip_path:{} line:{} rect:{} round_rect:{} text_layout:{} path:{} bitmap:{} render_node:{}",
        ops.len(),
        summary.save,
        summary.restore,
        summary.translate,
        summary.scale,
        summary.concat_matrix,
        summary.clip_rect,
        summary.clip_path,
        summary.line,
        summary.rect,
        summary.round_rect,
        summary.text_layout,
        summary.path,
        summary.bitmap,
        summary.render_node
    );
}

#[derive(Debug, Default)]
struct RuntimeCanvasRawOpSummary {
    save: usize,
    restore: usize,
    translate: usize,
    scale: usize,
    rotate: usize,
    concat_matrix: usize,
    clip_rect: usize,
    clip_path: usize,
    line: usize,
    rect: usize,
    circle: usize,
    round_rect: usize,
    text_layout: usize,
    path: usize,
    bitmap: usize,
    render_node: usize,
}

impl RuntimeCanvasRawOpSummary {
    fn record_ops(&mut self, ops: &[CanvasDrawOp]) {
        for op in ops {
            self.record_op(op);
        }
    }

    fn record_op(&mut self, op: &CanvasDrawOp) {
        match op {
            CanvasDrawOp::Save => self.save += 1,
            CanvasDrawOp::Restore => self.restore += 1,
            CanvasDrawOp::Translate { .. } => self.translate += 1,
            CanvasDrawOp::Scale { .. } => self.scale += 1,
            CanvasDrawOp::Rotate { .. } => self.rotate += 1,
            CanvasDrawOp::ConcatMatrix { .. } => self.concat_matrix += 1,
            CanvasDrawOp::ClipRect { .. } => self.clip_rect += 1,
            CanvasDrawOp::ClipPath { .. } => self.clip_path += 1,
            CanvasDrawOp::Line { .. } => self.line += 1,
            CanvasDrawOp::Rect { .. } => self.rect += 1,
            CanvasDrawOp::Circle { .. } => self.circle += 1,
            CanvasDrawOp::RoundRect { .. } => self.round_rect += 1,
            CanvasDrawOp::Text { .. } | CanvasDrawOp::TextLayout { .. } => self.text_layout += 1,
            CanvasDrawOp::Path { .. } => self.path += 1,
            CanvasDrawOp::Bitmap { .. } => self.bitmap += 1,
            CanvasDrawOp::RenderNode { .. } => self.render_node += 1,
        }
    }
}

fn runtime_canvas_ops_from_slice(
    runtime: &dyn FrameworkVm,
    graphics: &GraphicsState,
    ops: &[CanvasDrawOp],
    depth: usize,
) -> Vec<DexRuntimeCanvasOp> {
    if depth > 16 {
        return Vec::new();
    }

    ops.iter()
        .filter_map(|op| runtime_canvas_op_snapshot(runtime, graphics, op, depth))
        .collect()
}

fn runtime_canvas_op_snapshot(
    runtime: &dyn FrameworkVm,
    graphics: &GraphicsState,
    op: &CanvasDrawOp,
    depth: usize,
) -> Option<DexRuntimeCanvasOp> {
    match op {
        CanvasDrawOp::Save => Some(DexRuntimeCanvasOp::Save),
        CanvasDrawOp::Restore => Some(DexRuntimeCanvasOp::Restore),
        CanvasDrawOp::Translate { dx, dy } => {
            Some(DexRuntimeCanvasOp::Translate { dx: *dx, dy: *dy })
        }
        CanvasDrawOp::Scale { sx, sy } => Some(DexRuntimeCanvasOp::Scale { sx: *sx, sy: *sy }),
        CanvasDrawOp::Rotate { degrees } => Some(DexRuntimeCanvasOp::Rotate { degrees: *degrees }),
        CanvasDrawOp::ConcatMatrix { matrix } => Some(DexRuntimeCanvasOp::ConcatMatrix {
            values: runtime_matrix_values(graphics, matrix),
        }),
        CanvasDrawOp::ClipRect {
            left,
            top,
            right,
            bottom,
            op,
        } => Some(DexRuntimeCanvasOp::ClipRect {
            left: *left,
            top: *top,
            right: *right,
            bottom: *bottom,
            op: runtime_canvas_clip_op_snapshot(op),
        }),
        CanvasDrawOp::ClipPath { ops, op } => Some(DexRuntimeCanvasOp::ClipPath {
            ops: ops.clone(),
            op: runtime_canvas_clip_op_snapshot(op),
        }),
        CanvasDrawOp::Line {
            x1,
            y1,
            x2,
            y2,
            paint,
        } => Some(DexRuntimeCanvasOp::Line {
            x1: *x1,
            y1: *y1,
            x2: *x2,
            y2: *y2,
            color: runtime_paint_color(runtime, paint),
            blend_mode: runtime_paint_blend_mode(runtime, paint),
            stroke_width: runtime_paint_stroke_width(runtime, paint),
            stroke_cap: runtime_paint_stroke_cap(runtime, paint),
        }),
        CanvasDrawOp::Rect {
            left,
            top,
            right,
            bottom,
            paint,
        } => Some(DexRuntimeCanvasOp::Rect {
            left: *left,
            top: *top,
            right: *right,
            bottom: *bottom,
            color: runtime_paint_color(runtime, paint),
            blend_mode: runtime_paint_blend_mode(runtime, paint),
            paint_style: runtime_paint_style(runtime, paint),
        }),
        CanvasDrawOp::Circle {
            cx,
            cy,
            radius,
            paint,
        } => Some(DexRuntimeCanvasOp::Circle {
            cx: *cx,
            cy: *cy,
            radius: *radius,
            color: runtime_paint_color(runtime, paint),
            blend_mode: runtime_paint_blend_mode(runtime, paint),
            paint_style: runtime_paint_style(runtime, paint),
            stroke_width: runtime_paint_stroke_width(runtime, paint),
        }),
        CanvasDrawOp::RoundRect {
            left,
            top,
            right,
            bottom,
            rx,
            ry,
            paint,
        } => Some(DexRuntimeCanvasOp::RoundRect {
            left: *left,
            top: *top,
            right: *right,
            bottom: *bottom,
            rx: *rx,
            ry: *ry,
            color: runtime_paint_color(runtime, paint),
            blend_mode: runtime_paint_blend_mode(runtime, paint),
            paint_style: runtime_paint_style(runtime, paint),
        }),
        CanvasDrawOp::Text { text, x, y, paint } => {
            let text_size = runtime_paint_text_size(runtime, paint);

            Some(DexRuntimeCanvasOp::Text {
                text: text.clone(),
                x: *x,
                y: *y,
                color: runtime_paint_color(runtime, paint),
                text_size,
            })
        }
        CanvasDrawOp::TextLayout { text, paint, .. } => {
            let text_size = runtime_paint_text_size(runtime, paint);

            Some(DexRuntimeCanvasOp::Text {
                text: text.clone(),
                x: 0.0,
                y: text_size,
                color: runtime_paint_color(runtime, paint),
                text_size,
            })
        }
        CanvasDrawOp::Path { ops, paint } => Some(DexRuntimeCanvasOp::Path {
            ops: ops.clone(),
            color: runtime_paint_color(runtime, paint),
            blend_mode: runtime_paint_blend_mode(runtime, paint),
            paint_style: runtime_paint_style(runtime, paint),
        }),
        CanvasDrawOp::Bitmap {
            bitmap,
            source,
            destination,
            paint,
        } => runtime_canvas_bitmap_op_snapshot(
            runtime,
            graphics,
            bitmap,
            source,
            destination,
            paint,
            depth,
        ),
        CanvasDrawOp::RenderNode { render_node } => {
            let mut ops = graphics
                .render_node_draw_ops
                .get_value(render_node)
                .map(|ops| runtime_canvas_ops_from_slice(runtime, graphics, ops, depth + 1))
                .unwrap_or_default();
            if let Some(outline_clip) = runtime_render_node_outline_clip(runtime, render_node) {
                ops.insert(0, outline_clip);
            }

            // cite: frameworks-base RenderNode.java#setPosition, setAlpha, setScaleX, setScaleY, setClipToBounds
            Some(DexRuntimeCanvasOp::RenderNode {
                left: rt_int_field!(
                    runtime,
                    render_node,
                    &render_node_position_field("positionLeft"),
                )
                .unwrap_or(0) as f32,
                top: rt_int_field!(
                    runtime,
                    render_node,
                    &render_node_position_field("positionTop"),
                )
                .unwrap_or(0) as f32,
                right: rt_int_field!(
                    runtime,
                    render_node,
                    &render_node_position_field("positionRight"),
                )
                .unwrap_or(0) as f32,
                bottom: rt_int_field!(
                    runtime,
                    render_node,
                    &render_node_position_field("positionBottom"),
                )
                .unwrap_or(0) as f32,
                alpha: rt_float_field!(runtime, render_node, &render_node_alpha_field())
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0),
                scale_x: rt_float_field!(runtime, render_node, &render_node_scale_x_field())
                    .unwrap_or(1.0),
                scale_y: rt_float_field!(runtime, render_node, &render_node_scale_y_field())
                    .unwrap_or(1.0),
                clip_to_bounds: rt_int_field!(
                    runtime,
                    render_node,
                    &render_node_clip_to_bounds_field(),
                )
                .map(|value| value != 0)
                .unwrap_or(true),
                ops,
            })
        }
    }
}

// cite: frameworks-base RenderNode.java#setClipToOutline, setOutline
// cite: frameworks-base Outline.java#setRoundRect, canClip
fn runtime_render_node_outline_clip(
    runtime: &dyn FrameworkVm,
    render_node: &DexValue,
) -> Option<DexRuntimeCanvasOp> {
    if rt_int_field!(runtime, render_node, &render_node_clip_to_outline_field())? == 0 {
        return None;
    }
    let outline = runtime.read_stored_instance_field(render_node, &render_node_outline_field())?;
    let edge =
        |name: &str| rt_int_field!(runtime, &outline, &outline_field(name, &DexValue::Int(0)));

    Some(DexRuntimeCanvasOp::ClipRect {
        left: edge("roundRectLeft")? as f32,
        top: edge("roundRectTop")? as f32,
        right: edge("roundRectRight")? as f32,
        bottom: edge("roundRectBottom")? as f32,
        op: DexRuntimeCanvasClipOp::Intersect,
    })
}

fn runtime_canvas_clip_op_snapshot(op: &DexValue) -> DexRuntimeCanvasClipOp {
    match op {
        DexValue::Reference(value) if value.ends_with(".DIFFERENCE") => {
            DexRuntimeCanvasClipOp::Difference
        }
        _ => DexRuntimeCanvasClipOp::Intersect,
    }
}

fn runtime_matrix_values(graphics: &GraphicsState, matrix: &DexValue) -> [f32; 9] {
    graphics
        .matrix_values
        .get_value(matrix)
        .cloned()
        .unwrap_or_else(AndroidMatrixState::identity)
        .values
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RuntimeCanvasRect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

fn runtime_canvas_bitmap_op_snapshot(
    runtime: &dyn FrameworkVm,
    graphics: &GraphicsState,
    bitmap: &DexValue,
    source: &DexValue,
    destination: &DexValue,
    paint: &DexValue,
    depth: usize,
) -> Option<DexRuntimeCanvasOp> {
    let bitmap_width = runtime_bitmap_dimension(runtime, bitmap, "width")?;
    let bitmap_height = runtime_bitmap_dimension(runtime, bitmap, "height")?;
    let destination = runtime_canvas_rect(runtime, destination)?;
    let source = runtime_canvas_source_rect(runtime, source, bitmap_width, bitmap_height)?;
    let ops = runtime_bitmap_canvas_ops_snapshot(runtime, graphics, bitmap, depth + 1);
    let encoded_image = graphics
        .bitmap_encoded_images
        .get(&map_identity_key(bitmap))
        .cloned();
    // cite: frameworks-base BaseCanvas.java#drawBitmap
    let (color, blend_mode, color_filter) = if matches!(paint, DexValue::Null | DexValue::Int(0)) {
        (0xff00_0000, DexRuntimeCanvasBlendMode::SrcOver, None)
    } else {
        (
            runtime_paint_color(runtime, paint),
            runtime_paint_blend_mode(runtime, paint),
            runtime_paint_color_filter(runtime, paint)?,
        )
    };

    Some(DexRuntimeCanvasOp::Bitmap {
        left: destination.left,
        top: destination.top,
        right: destination.right,
        bottom: destination.bottom,
        source_left: source.left,
        source_top: source.top,
        source_right: source.right,
        source_bottom: source.bottom,
        bitmap_width,
        bitmap_height,
        color,
        blend_mode,
        color_filter,
        alpha_mask: runtime_bitmap_is_alpha_mask(runtime, bitmap),
        encoded_image,
        ops,
    })
}

fn runtime_bitmap_is_alpha_mask(runtime: &dyn FrameworkVm, bitmap: &DexValue) -> bool {
    // cite: frameworks-base Bitmap.java#ALPHA_8
    matches!(
        runtime_instance_field(
            runtime,
            bitmap,
            &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
        ),
        Some(DexValue::Reference(value)) if value.ends_with(".ALPHA_8")
    )
}

fn runtime_paint_color_filter(
    runtime: &dyn FrameworkVm,
    paint: &DexValue,
) -> Option<Option<DexRuntimeCanvasColorFilter>> {
    // cite: frameworks-base Paint.java#setColorFilter
    let filter = match runtime_instance_field(runtime, paint, &paint_color_filter_field()) {
        None | Some(DexValue::Null) | Some(DexValue::Int(0)) => return Some(None),
        Some(filter) => filter.clone(),
    };
    // cite: frameworks-base BlendModeColorFilter.java#BlendModeColorFilter
    // cite: frameworks-base PorterDuffColorFilter.java#PorterDuffColorFilter
    // cite: frameworks-base BlendMode.java#fromValue
    // cite: frameworks-base PorterDuff.java#Mode
    let (color, blend_mode) = if let Some(color) =
        rt_int_field!(runtime, &filter, &blend_mode_color_filter_color_field())
    {
        let DexValue::Reference(mode) =
            runtime_instance_field(runtime, &filter, &blend_mode_color_filter_mode_field())?
        else {
            return None;
        };
        (color as u32, runtime_canvas_blend_mode_value(&mode)?)
    } else {
        let color = rt_int_field!(
                runtime,
                &filter,
                &crate::framework::android::graphics::color_filter::porter_duff_color_filter_color_field()
            )? as u32;
        let DexValue::Reference(mode) = runtime_instance_field(
            runtime,
            &filter,
            &crate::framework::android::graphics::color_filter::porter_duff_color_filter_mode_field(
            ),
        )?
        else {
            return None;
        };
        let mapped = match mode.rsplit('.').next()? {
            "MULTIPLY" => DexRuntimeCanvasBlendMode::Modulate,
            "ADD" => DexRuntimeCanvasBlendMode::Plus,
            _ => runtime_canvas_blend_mode_value(&mode)?,
        };
        (color, mapped)
    };

    Some(Some(DexRuntimeCanvasColorFilter { color, blend_mode }))
}

fn runtime_bitmap_dimension(
    runtime: &dyn FrameworkVm,
    bitmap: &DexValue,
    name: &str,
) -> Option<u32> {
    let value = runtime_instance_int_field(runtime, bitmap, &bitmap_int_field(name))?;
    u32::try_from(value).ok().filter(|value| *value > 0)
}

fn runtime_canvas_source_rect(
    runtime: &dyn FrameworkVm,
    source: &DexValue,
    bitmap_width: u32,
    bitmap_height: u32,
) -> Option<RuntimeCanvasRect> {
    if matches!(source, DexValue::Null) {
        return Some(RuntimeCanvasRect {
            left: 0.0,
            top: 0.0,
            right: bitmap_width as f32,
            bottom: bitmap_height as f32,
        });
    }

    runtime_canvas_rect(runtime, source)
}

fn runtime_canvas_rect(runtime: &dyn FrameworkVm, rect: &DexValue) -> Option<RuntimeCanvasRect> {
    Some(RuntimeCanvasRect {
        left: runtime_canvas_rect_field(runtime, rect, "left")?,
        top: runtime_canvas_rect_field(runtime, rect, "top")?,
        right: runtime_canvas_rect_field(runtime, rect, "right")?,
        bottom: runtime_canvas_rect_field(runtime, rect, "bottom")?,
    })
}

fn runtime_canvas_rect_field(
    runtime: &dyn FrameworkVm,
    rect: &DexValue,
    name: &str,
) -> Option<f32> {
    if let Some(value) = runtime_instance_int_field(runtime, rect, &rect_int_field(name)) {
        return Some(value as f32);
    }

    runtime_instance_float_field(runtime, rect, &rectf_float_field(name))
}

fn runtime_bitmap_canvas_ops_snapshot(
    runtime: &dyn FrameworkVm,
    graphics: &GraphicsState,
    bitmap: &DexValue,
    depth: usize,
) -> Vec<DexRuntimeCanvasOp> {
    if depth > 16 {
        return Vec::new();
    }

    let Some(canvas_key) = runtime_bitmap_canvas_key(runtime, graphics, bitmap) else {
        return Vec::new();
    };
    let Some(ops) = graphics.canvas_draw_ops.get(&canvas_key) else {
        return Vec::new();
    };

    runtime_canvas_ops_from_slice(runtime, graphics, ops, depth)
}

fn runtime_bitmap_canvas_key(
    runtime: &dyn FrameworkVm,
    graphics: &GraphicsState,
    bitmap: &DexValue,
) -> Option<String> {
    let bitmap_key = map_identity_key(bitmap);
    let canvas_bitmap_signature = canvas_bitmap_field().display_signature();
    let owner = graphics.bitmap_canvas_owners.get(&bitmap_key)?;
    let still_bound = runtime
        .get_raw_field(owner, &canvas_bitmap_signature)
        .as_ref()
        .map(map_identity_key)
        == Some(bitmap_key);
    still_bound.then(|| owner.clone())
}

fn runtime_paint_color(runtime: &dyn FrameworkVm, paint: &DexValue) -> u32 {
    let color =
        rt_int_field!(runtime, paint, &paint_color_field()).unwrap_or(0xff00_0000u32 as i32) as u32;
    let alpha = rt_int_field!(runtime, paint, &paint_alpha_field())
        .unwrap_or(((color >> 24) & 0xff) as i32)
        .clamp(0, 255) as u32;

    (color & 0x00ff_ffff) | (alpha << 24)
}

fn runtime_paint_blend_mode(
    runtime: &dyn FrameworkVm,
    paint: &DexValue,
) -> DexRuntimeCanvasBlendMode {
    // cite: frameworks-base Paint.java#setBlendMode
    match runtime_instance_field(runtime, paint, &paint_blend_mode_field()) {
        Some(DexValue::Reference(value)) => {
            runtime_canvas_blend_mode_value(&value).unwrap_or(DexRuntimeCanvasBlendMode::SrcOver)
        }
        _ => DexRuntimeCanvasBlendMode::SrcOver,
    }
}

fn runtime_canvas_blend_mode_value(value: &str) -> Option<DexRuntimeCanvasBlendMode> {
    // cite: frameworks-base BlendMode.java#CLEAR, SRC, DST, SRC_OVER, DST_OVER, SRC_IN, DST_IN, SRC_OUT, DST_OUT, SRC_ATOP, DST_ATOP, XOR, PLUS, MODULATE, SCREEN, OVERLAY, DARKEN, LIGHTEN, COLOR_DODGE, COLOR_BURN, HARD_LIGHT, SOFT_LIGHT, DIFFERENCE, EXCLUSION, MULTIPLY, HUE, SATURATION, COLOR, LUMINOSITY
    Some(match value.rsplit('.').next().unwrap_or(value) {
        "CLEAR" => DexRuntimeCanvasBlendMode::Clear,
        "SRC" => DexRuntimeCanvasBlendMode::Src,
        "DST" => DexRuntimeCanvasBlendMode::Dst,
        "SRC_OVER" => DexRuntimeCanvasBlendMode::SrcOver,
        "DST_OVER" => DexRuntimeCanvasBlendMode::DstOver,
        "SRC_IN" => DexRuntimeCanvasBlendMode::SrcIn,
        "DST_IN" => DexRuntimeCanvasBlendMode::DstIn,
        "SRC_OUT" => DexRuntimeCanvasBlendMode::SrcOut,
        "DST_OUT" => DexRuntimeCanvasBlendMode::DstOut,
        "SRC_ATOP" => DexRuntimeCanvasBlendMode::SrcAtop,
        "DST_ATOP" => DexRuntimeCanvasBlendMode::DstAtop,
        "XOR" => DexRuntimeCanvasBlendMode::Xor,
        "PLUS" | "ADD" => DexRuntimeCanvasBlendMode::Plus,
        "MODULATE" => DexRuntimeCanvasBlendMode::Modulate,
        "SCREEN" => DexRuntimeCanvasBlendMode::Screen,
        "OVERLAY" => DexRuntimeCanvasBlendMode::Overlay,
        "DARKEN" => DexRuntimeCanvasBlendMode::Darken,
        "LIGHTEN" => DexRuntimeCanvasBlendMode::Lighten,
        "COLOR_DODGE" => DexRuntimeCanvasBlendMode::ColorDodge,
        "COLOR_BURN" => DexRuntimeCanvasBlendMode::ColorBurn,
        "HARD_LIGHT" => DexRuntimeCanvasBlendMode::HardLight,
        "SOFT_LIGHT" => DexRuntimeCanvasBlendMode::SoftLight,
        "DIFFERENCE" => DexRuntimeCanvasBlendMode::Difference,
        "EXCLUSION" => DexRuntimeCanvasBlendMode::Exclusion,
        "MULTIPLY" => DexRuntimeCanvasBlendMode::Multiply,
        "HUE" => DexRuntimeCanvasBlendMode::Hue,
        "SATURATION" => DexRuntimeCanvasBlendMode::Saturation,
        "COLOR" => DexRuntimeCanvasBlendMode::Color,
        "LUMINOSITY" => DexRuntimeCanvasBlendMode::Luminosity,
        _ => return None,
    })
}

fn runtime_paint_style(runtime: &dyn FrameworkVm, paint: &DexValue) -> DexRuntimeCanvasPaintStyle {
    match runtime_instance_field(runtime, paint, &paint_style_field()) {
        Some(DexValue::Reference(value)) if value.ends_with(".STROKE") => {
            DexRuntimeCanvasPaintStyle::Stroke
        }
        Some(DexValue::Reference(value)) if value.ends_with(".FILL_AND_STROKE") => {
            DexRuntimeCanvasPaintStyle::FillAndStroke
        }
        _ => DexRuntimeCanvasPaintStyle::Fill,
    }
}

fn runtime_paint_stroke_width(runtime: &dyn FrameworkVm, paint: &DexValue) -> f32 {
    runtime_instance_float_field(runtime, paint, &paint_stroke_width_field()).unwrap_or(0.0)
}

fn runtime_paint_stroke_cap(
    runtime: &dyn FrameworkVm,
    paint: &DexValue,
) -> DexRuntimeCanvasStrokeCap {
    match runtime_instance_field(runtime, paint, &paint_stroke_cap_field()) {
        Some(DexValue::Reference(value)) if value.ends_with(".ROUND") => {
            DexRuntimeCanvasStrokeCap::Round
        }
        Some(DexValue::Reference(value)) if value.ends_with(".SQUARE") => {
            DexRuntimeCanvasStrokeCap::Square
        }
        _ => DexRuntimeCanvasStrokeCap::Butt,
    }
}

fn runtime_paint_text_size(runtime: &dyn FrameworkVm, paint: &DexValue) -> f32 {
    runtime_instance_float_field(runtime, paint, &paint_text_size_field()).unwrap_or(16.0)
}

fn runtime_instance_int_field(
    runtime: &dyn FrameworkVm,
    object: &DexValue,
    field: &DexFieldId,
) -> Option<i32> {
    let DexValue::Int(value) = runtime_instance_field(runtime, object, field)? else {
        return None;
    };

    Some(value)
}

fn runtime_instance_float_field(
    runtime: &dyn FrameworkVm,
    object: &DexValue,
    field: &DexFieldId,
) -> Option<f32> {
    match runtime_instance_field(runtime, object, field)? {
        DexValue::Float(value) => Some(value),
        DexValue::Int(bits) => Some(f32::from_bits(bits as u32)),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Long(_)
        | DexValue::String(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => None,
    }
}

fn runtime_instance_field(
    runtime: &dyn FrameworkVm,
    object: &DexValue,
    field: &DexFieldId,
) -> Option<DexValue> {
    runtime.read_stored_instance_field(object, field)
}

fn runtime_char_sequence_text(runtime: &dyn FrameworkVm, value: &DexValue) -> Option<String> {
    match value {
        DexValue::String(text) => Some(text.clone().to_string()),
        DexValue::Object(_) | DexValue::Reference(_) => {
            let text = runtime.framework().text.borrow();
            text.string_values
                .get_value(value)
                .or_else(|| text.string_builder_values.get_value(value))
                .cloned()
        }
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_) => None,
    }
}

struct ViewFieldSnapshot {
    texts: Vec<DexViewText>,
    cursors: Vec<DexViewTextCursor>,
    images: Vec<DexViewImage>,
    visibilities: Vec<DexViewVisibility>,
    transparent_view_ids: Vec<i32>,
    enabled_states: Vec<DexViewEnabled>,
}

fn view_field_snapshot(
    runtime: &dyn FrameworkVm,
    focused_view_key: Option<&str>,
    active_content_layout_ids: &[i32],
) -> ViewFieldSnapshot {
    let text_field = text_view_text_field().display_signature();
    let visibility_field = view_visibility_field().display_signature();
    let alpha_field = view_float_field("alpha").display_signature();
    let enabled_field = view_enabled_field().display_signature();
    let drawable_field = image_view_drawable_field().display_signature();
    let start_field = text_view_selection_start_field().display_signature();
    let end_field = text_view_selection_end_field().display_signature();
    let cursor_visible_field = text_view_cursor_visible_field().display_signature();

    let mut texts: BTreeMap<i32, (u8, String)> = BTreeMap::new();
    let mut visibilities: BTreeMap<i32, (u8, i32)> = BTreeMap::new();
    let mut transparent: BTreeMap<i32, (u8, bool)> = BTreeMap::new();
    let mut enabled_states: BTreeMap<i32, (u8, bool)> = BTreeMap::new();
    let mut images: BTreeMap<i32, (u8, u32)> = BTreeMap::new();
    let mut cursors = Vec::new();

    let mut slot_cache: Option<(u32, [Option<u16>; 6])> = None;
    let signatures = [
        text_field.as_str(),
        visibility_field.as_str(),
        drawable_field.as_str(),
        start_field.as_str(),
        end_field.as_str(),
        cursor_visible_field.as_str(),
    ];

    let _ = (&signatures, &mut slot_cache);
    for (reference_key, object_fields) in runtime.snapshot_reference_fields() {
        let reference = reference_key
            .strip_prefix("reference:")
            .unwrap_or(&reference_key);
        if reference.contains("/inst/") {
            continue;
        }
        let Some(view_id) = view_id_from_reference(reference) else {
            continue;
        };
        let priority = view_reference_priority(reference, active_content_layout_ids);
        let field = |_index: usize, signature: &str| -> Option<DexValue> {
            object_fields
                .iter()
                .find(|(sig, _)| sig == signature)
                .map(|(_, val)| val.clone())
        };

        if let Some(value) = field(0, &text_field) {
            if let Some(text) = runtime.char_sequence_text(&value) {
                match texts.get(&view_id) {
                    Some((existing, _)) if *existing > priority => {}
                    _ => {
                        texts.insert(view_id, (priority, text));
                    }
                }
            }
        }

        if let Some(DexValue::Int(visibility)) = field(1, &visibility_field) {
            match visibilities.get(&view_id) {
                Some((existing, _)) if *existing > priority => {}
                _ => {
                    visibilities.insert(view_id, (priority, visibility));
                }
            }
        }

        // cite: frameworks-base View.java#setAlpha, isVisibleToUser
        let alpha = match field(6, &alpha_field) {
            Some(DexValue::Float(alpha)) => Some(alpha),
            Some(DexValue::Int(bits)) => Some(f32::from_bits(bits as u32)),
            _ => None,
        };
        if let Some(alpha) = alpha {
            match transparent.get(&view_id) {
                Some((existing, _)) if *existing > priority => {}
                _ => {
                    transparent.insert(view_id, (priority, alpha <= 0.0));
                }
            }
        }

        if let Some(DexValue::Int(enabled)) = field(6, &enabled_field) {
            match enabled_states.get(&view_id) {
                Some((existing, _)) if *existing > priority => {}
                _ => {
                    enabled_states.insert(view_id, (priority, enabled != 0));
                }
            }
        }

        if let Some(value) = field(2, &drawable_field) {
            if let Some(drawable_resource_id) =
                drawable_resource_id_from_snapshot_field(runtime, &value)
            {
                match images.get(&view_id) {
                    Some((existing, _)) if *existing > priority => {}
                    _ => {
                        images.insert(view_id, (priority, drawable_resource_id));
                    }
                }
            }
        }

        if focused_view_key.is_some_and(|focused| {
            focused
                .strip_prefix("reference:")
                .is_some_and(|rest| rest == reference)
        }) {
            if let Some(DexValue::Int(selection_start)) = field(3, &start_field) {
                let selection_end = field(4, &end_field)
                    .as_ref()
                    .and_then(dex_int_value)
                    .unwrap_or(selection_start);
                let cursor_visible = field(5, &cursor_visible_field)
                    .as_ref()
                    .and_then(dex_int_value)
                    .unwrap_or(1)
                    != 0;
                cursors.push(DexViewTextCursor {
                    view_id,
                    selection_start,
                    selection_end,
                    cursor_visible,
                });
            }
        }
    }

    cursors.sort_by_key(|cursor| cursor.view_id);

    ViewFieldSnapshot {
        texts: texts
            .into_iter()
            .map(|(view_id, (_, text))| DexViewText { view_id, text })
            .collect(),
        cursors,
        images: images
            .into_iter()
            .map(|(view_id, (_, drawable_resource_id))| DexViewImage {
                view_id,
                drawable_resource_id,
            })
            .collect(),
        visibilities: visibilities
            .into_iter()
            .map(|(view_id, (_, visibility))| DexViewVisibility {
                view_id,
                visibility,
            })
            .collect(),
        transparent_view_ids: transparent
            .into_iter()
            .filter(|(_, (_, transparent))| *transparent)
            .map(|(view_id, _)| view_id)
            .collect(),
        enabled_states: enabled_states
            .into_iter()
            .map(|(view_id, (_, enabled))| DexViewEnabled { view_id, enabled })
            .collect(),
    }
}

// cite: frameworks-base ActivityThread.java#performLaunchActivity
fn view_reference_priority(reference: &str, active_content_layout_ids: &[i32]) -> u8 {
    if reference.starts_with("Landroid/view/View;:id/") {
        return 0;
    }

    match layout_id_from_reference_str(reference) {
        Some(layout_id) if active_content_layout_ids.contains(&layout_id) => 2,
        _ => 1,
    }
}

fn dex_int_value(value: &DexValue) -> Option<i32> {
    let DexValue::Int(value) = value else {
        return None;
    };

    Some(*value)
}

pub(crate) fn drawable_resource_id_from_value(value: &DexValue) -> Option<u32> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    let (descriptor, resource_id) = reference.split_once(":resource:")?;
    if !descriptor.starts_with("Landroid/graphics/drawable/") || !descriptor.ends_with(';') {
        return None;
    }
    let resource_id = resource_id.parse::<i32>().ok()?;

    u32::try_from(resource_id).ok()
}

// cite: frameworks-base BitmapFactory.java#decodeResource
// cite: frameworks-base BitmapDrawable.java#BitmapDrawable
fn drawable_resource_id_from_snapshot_field(
    runtime: &dyn FrameworkVm,
    value: &DexValue,
) -> Option<u32> {
    match value {
        DexValue::Reference(_) => drawable_resource_id_from_value(value),
        DexValue::Object(_) => {
            match runtime.read_stored_instance_field(value, &bitmap_drawable_resource_id_field())? {
                DexValue::Int(resource_id) => u32::try_from(resource_id).ok(),
                _ => None,
            }
        }
        _ => None,
    }
}

fn options_menu_snapshot(items: &[RuntimeMenuItem]) -> Vec<DexMenuItem> {
    items
        .iter()
        .filter(|item| item.visible)
        .map(|item| DexMenuItem {
            item_id: item.item_id,
            title: item.title.clone(),
            icon_resource: item.icon_resource.and_then(|id| u32::try_from(id).ok()),
            show_as_action: item.show_as_action,
            enabled: item.enabled,
            visible: item.visible,
        })
        .collect()
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn has_dex_method_code(&self, method: &DexMethodId) -> bool {
        self.resolve_exact_method(method)
            .ok()
            .flatten()
            .is_some_and(|resolved| resolved.encoded_method.code_offset != 0)
    }

    pub(crate) fn current_window_metrics(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let metrics =
            DexValue::Reference(std::rc::Rc::from("Landroid/view/WindowMetrics;:current"));
        let bounds = DexValue::Reference(std::rc::Rc::from(
            "Landroid/graphics/Rect;:window-metrics:current",
        ));
        self.write_window_metrics_bounds(&metrics, &bounds)?;

        Some(metrics)
    }

    pub(crate) fn write_window_metrics_bounds(
        &self,
        metrics: &DexValue,
        bounds: &DexValue,
    ) -> Option<()> {
        let display_size = self.display_size();
        // cite: frameworks-base WindowMetricsController.java#getCurrentWindowMetrics, getWindowMetricsInternal
        // cite: frameworks-base WindowMetrics.java#getBounds
        for (name, value) in [
            ("left", 0),
            ("top", 0),
            ("right", display_size.width_i32()),
            ("bottom", display_size.height_i32()),
        ] {
            if !self.write_stored_instance_field(
                bounds,
                &rect_int_field(name),
                DexValue::Int(value),
            ) {
                return None;
            }
        }

        self.write_stored_instance_field(metrics, &window_metrics_bounds_field(), bounds.clone())
            .then_some(())
    }

    pub(crate) fn action_bar_title_argument(&self, value: &DexValue) -> Result<Option<String>> {
        match value {
            DexValue::String(text) => Ok(Some(text.clone().to_string())),
            DexValue::Int(resource_id) => {
                let resource_id = u32::try_from(*resource_id).map_err(|error| {
                    FenestraError::with_source(
                        format!("ActionBar title resource ID is negative: {resource_id}"),
                        error,
                    )
                })?;
                let title = self
                    .resolve_string_resource_text(resource_id)?
                    .ok_or_else(|| {
                        FenestraError::new(format!(
                            "ActionBar title string resource 0x{resource_id:08x} was not found"
                        ))
                    })?;
                Ok(Some(title))
            }
            DexValue::Object(_) | DexValue::Reference(_) => Ok(self.char_sequence_text(value)),
            DexValue::Null | DexValue::Uninitialized | DexValue::Long(_) | DexValue::Float(_) => {
                Ok(None)
            }
        }
    }
}

fn activity_overlays_snapshot(app: &AppState) -> Vec<DexActivityOverlay> {
    app.active_menu_overlays
        .iter()
        .map(|overlay| DexActivityOverlay {
            anchor_view_id: overlay.anchor_view_id,
            items: overlay
                .items
                .iter()
                .map(|item| DexActivityOverlayItem {
                    item_id: item.item_id,
                    text: item.title.clone(),
                    enabled: item.enabled,
                })
                .collect(),
        })
        .collect()
}

// cite: frameworks-base Dialog.java#getWindow, findViewById
// cite: frameworks-base PhoneWindow.java#getDecorView
fn dialog_subtree_view_fields(
    runtime: &dyn FrameworkVm,
    view_state: &ViewState,
    dialog_key: &str,
) -> Option<DexDialogViewFields> {
    let decor = dialog_decor_view_reference(dialog_key);
    let decor_key = map_identity_key(&decor);
    if !view_state.view_group_children.contains_key(&decor_key) {
        return None;
    }
    let text_field = text_view_text_field();
    let visibility_field = view_visibility_field();
    let enabled_field = view_enabled_field();
    let drawable_field = image_view_drawable_field();

    let mut texts: BTreeMap<i32, String> = BTreeMap::new();
    let mut images: BTreeMap<i32, u32> = BTreeMap::new();
    let mut visibilities: BTreeMap<i32, i32> = BTreeMap::new();
    let mut enabled_states: BTreeMap<i32, bool> = BTreeMap::new();
    let mut click_listeners: BTreeMap<i32, String> = BTreeMap::new();

    let mut visited = HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(decor);
    let mut found_any_view = false;

    while let Some(node) = queue.pop_front() {
        let node_key = map_identity_key(&node);
        if !visited.insert(node_key.clone()) {
            continue;
        }
        if let Some(children) = view_state.view_group_children.get(&node_key) {
            for child in children {
                queue.push_back(child.clone());
            }
        }
        let view_id = runtime
            .view_id_from_value(&node)
            .or_else(|| view_id_from_identity_key(&node_key));
        let Some(view_id) = view_id else {
            continue;
        };
        if view_id == ANDROID_CONTENT_VIEW_ID {
            continue;
        }
        found_any_view = true;
        if let Some(value) = runtime.read_stored_instance_field(&node, &text_field) {
            if let Some(text) = runtime.char_sequence_text(&value) {
                texts.insert(view_id, text);
            }
        }
        if let Some(DexValue::Int(visibility)) =
            runtime.read_stored_instance_field(&node, &visibility_field)
        {
            visibilities.insert(view_id, visibility);
        }
        if let Some(DexValue::Int(enabled)) =
            runtime.read_stored_instance_field(&node, &enabled_field)
        {
            enabled_states.insert(view_id, enabled != 0);
        }
        if let Some(value) = runtime.read_stored_instance_field(&node, &drawable_field) {
            if let Some(resource_id) = drawable_resource_id_from_snapshot_field(runtime, &value) {
                images.insert(view_id, resource_id);
            }
        }
        if let Some(listener) = view_state.view_click_listeners.get(&node_key) {
            if let Some(listener_class) = value_class_descriptor(listener) {
                click_listeners.insert(view_id, listener_class.to_owned());
            }
        }
    }

    if !found_any_view {
        return None;
    }

    Some(DexDialogViewFields {
        texts: texts
            .into_iter()
            .map(|(view_id, text)| DexViewText { view_id, text })
            .collect(),
        images: images
            .into_iter()
            .map(|(view_id, drawable_resource_id)| DexViewImage {
                view_id,
                drawable_resource_id,
            })
            .collect(),
        visibilities: visibilities
            .into_iter()
            .map(|(view_id, visibility)| DexViewVisibility {
                view_id,
                visibility,
            })
            .collect(),
        enabled_states: enabled_states
            .into_iter()
            .map(|(view_id, enabled)| DexViewEnabled { view_id, enabled })
            .collect(),
        click_listeners: click_listeners
            .into_iter()
            .map(|(view_id, listener)| DexViewClickListener { view_id, listener })
            .collect(),
    })
}

fn dialog_overlays_snapshot(
    runtime: &dyn FrameworkVm,
    app: &AppState,
    view_state: &ViewState,
) -> Vec<DexDialogOverlay> {
    app.active_dialog_overlays
        .iter()
        .map(|overlay| DexDialogOverlay {
            title: overlay.title.clone(),
            content_layouts: overlay.content_layouts.clone(),
            items: overlay
                .items
                .iter()
                .map(|item| DexDialogItem {
                    text: item.text.clone(),
                    enabled: item.enabled,
                    selected: item.selected,
                })
                .chain(overlay.input_value.iter().map(|value| DexDialogItem {
                    text: format!("{value}\u{2038}"),
                    enabled: true,
                    selected: false,
                }))
                .collect(),
            buttons: overlay
                .buttons
                .iter()
                .map(|button| DexDialogButton {
                    text: button.text.clone(),
                    enabled: button.enabled,
                })
                .collect(),
            view_fields: dialog_subtree_view_fields(runtime, view_state, &overlay.dialog_key),
        })
        .collect()
}

fn adapter_rows_snapshot(adapter_rows: &HashMap<i32, DexAdapterRows>) -> Vec<DexAdapterRows> {
    let mut snapshot: Vec<DexAdapterRows> = adapter_rows.values().cloned().collect();
    snapshot.sort_by_key(|rows| rows.adapter_view_id);
    snapshot
}

fn click_listener_snapshot(listeners: &HashMap<String, DexValue>) -> Vec<DexViewClickListener> {
    let mut snapshot = Vec::new();

    for (view_key, listener) in listeners {
        if view_key.contains("/inst/") {
            continue;
        }
        let Some(view_id) = view_id_from_identity_key(view_key) else {
            continue;
        };

        snapshot.push(DexViewClickListener {
            view_id,
            listener: listener.to_string(),
        });
    }

    snapshot.sort_by_key(|listener| listener.view_id);
    snapshot
}

fn declared_on_click_snapshot(
    handlers: &HashMap<String, String>,
) -> Vec<DexDeclaredOnClickHandler> {
    let mut snapshot = Vec::new();

    for (view_key, method_name) in handlers {
        if view_key.contains("/inst/") {
            continue;
        }
        let Some(view_id) = view_id_from_identity_key(view_key) else {
            continue;
        };

        snapshot.push(DexDeclaredOnClickHandler {
            view_id,
            method_name: method_name.clone(),
        });
    }

    snapshot.sort_by_key(|handler| handler.view_id);
    snapshot
}

fn view_id_from_identity_key(value: &str) -> Option<i32> {
    view_id_from_reference(value.strip_prefix("reference:")?)
}

fn view_id_from_reference(reference: &str) -> Option<i32> {
    if let Some((descriptor, view_id)) = reference.rsplit_once(":id/") {
        if reference_descriptor(descriptor) == Some(descriptor) {
            return view_id.parse().ok();
        }
    }
    let (head, view_id) = reference.rsplit_once("/id/")?;
    if !head.contains(":layout/") {
        return None;
    }
    view_id.parse().ok()
}
