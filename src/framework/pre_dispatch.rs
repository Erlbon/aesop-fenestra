use crate::framework::prelude::*;

// cite: frameworks-base MenuInflater.java#inflate
fn is_menu_inflater_inflate_method(method: &DexMethodId) -> bool {
    method.name == "inflate" && method.proto.descriptor_is("(ILandroid/view/Menu;)V")
}

// cite: frameworks-base Activity.java#setContentView
fn records_content_view_method(method: &DexMethodId) -> bool {
    method.name == "setContentView"
        && matches!(
            method.proto.descriptor().as_str(),
            "(Landroid/view/View;)V"
                | "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"
        )
}

// cite: androidx RecyclerView.java#setAdapter, notifyDataSetChanged
fn is_adapter_observer_method(method: &DexMethodId) -> bool {
    matches!(
        method.name.as_str(),
        "setAdapter"
            | "notifyDataSetChanged"
            | "notifyItemInserted"
            | "notifyItemRemoved"
            | "notifyItemChanged"
            | "notifyItemRangeChanged"
            | "notifyItemRangeInserted"
            | "notifyItemRangeRemoved"
    )
}

pub(crate) fn method_has_host_observer(method: &DexMethodId) -> bool {
    is_menu_inflater_inflate_method(method)
        || records_content_view_method(method)
        || is_adapter_observer_method(method)
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn observe_method_before(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
    ) -> Result<Option<DexExecutionResult>> {
        if is_menu_inflater_inflate_method(method) {
            self.record_menu_inflate(invocation)?;
            if self.resolve_exact_method(method)?.is_none() {
                self.sync_inflated_menu_items(invocation)?;
                return Ok(Some(DexExecutionResult::Void));
            }
        }
        if records_content_view_method(method) {
            self.record_content_view_argument(invocation, 1);
        }
        Ok(None)
    }

    pub(crate) fn observe_method_after(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
    ) -> Result<()> {
        if is_menu_inflater_inflate_method(method) {
            self.sync_inflated_menu_items(invocation)?;
        }
        Ok(())
    }

    pub(crate) fn dispatch_pre_virtual_framework_method(
        &self,
        method: &DexMethodId,
        proto_descriptor: &str,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        if adapter_view_set_adapter_method(method) {
            if let (Some(adapter_view), Some(adapter)) =
                (invocation.arguments.first(), invocation.arguments.get(1))
            {
                if dex_value_is_object_like(adapter_view) {
                    self.bind_adapter_view(invocation, adapter_view, adapter, depth)?;
                    return Ok(Some(DexExecutionResult::Void));
                }
            }
        }

        if method.name == "setAdapter"
            && proto_descriptor == "(Landroidx/recyclerview/widget/RecyclerView$Adapter;)V"
        {
            if let (Some(recycler_view), Some(adapter)) =
                (invocation.arguments.first(), invocation.arguments.get(1))
            {
                if dex_value_is_object_like(recycler_view) {
                    let adapter = adapter.clone();
                    let recycler_view = recycler_view.clone();
                    self.recycler_view_set_adapter(invocation);
                    if dex_value_is_object_like(&adapter) {
                        self.framework()
                            .view
                            .borrow_mut()
                            .adapter_bound_view
                            .insert(map_identity_key(&adapter), recycler_view.clone());
                        self.materialize_recycler_view(&recycler_view, &adapter, depth)?;
                    } else {
                        self.clear_view_group_children(&recycler_view);
                        if let Some(view_id) = self.view_id_from_value(&recycler_view) {
                            self.clear_adapter_rows(view_id);
                        }
                    }
                    return Ok(Some(DexExecutionResult::Void));
                }
            }
        }

        if matches!(
            method.name.as_str(),
            "notifyDataSetChanged"
                | "notifyItemInserted"
                | "notifyItemRemoved"
                | "notifyItemChanged"
                | "notifyItemRangeChanged"
                | "notifyItemRangeInserted"
                | "notifyItemRangeRemoved"
        ) && invocation
            .arguments
            .first()
            .is_some_and(dex_value_is_object_like)
        {
            if let Some(adapter) = invocation.arguments.first() {
                if self.notify_adapter_changed(adapter, depth)? {
                    return Ok(Some(DexExecutionResult::Void));
                }
            }
        }

        if activity_set_content_view_runtime_view_method(method) {
            self.activity_set_content_view_runtime_view(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if view_group_add_view_runtime_child_method(method) {
            self.view_group_add_view_runtime_child(method, invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if view_group_remove_all_views_method(method) {
            self.view_group_remove_all_views_checked(invocation)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if view_group_draw_child_method(method) {
            let handled = self.view_group_draw_child(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Int(handled)));
        }

        if arrays_sort_object_with_comparator_method(method) {
            self.arrays_sort_object_with_comparator(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if arrays_sort_object_range_method(method) {
            self.arrays_sort_object_range_with_comparator(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if collections_sort_list_with_comparator_method(method) {
            self.collections_sort_list_with_comparator(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if self.tree_set_add_value_method(method, invocation) {
            let added = self.tree_set_add_value(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Int(added)));
        }

        if method.name == "finish"
            && proto_descriptor == "()V"
            && self.is_activity_class(&method.class_descriptor)
        {
            self.finish_activity(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if method.name == "startActivity"
            && matches!(
                proto_descriptor,
                "(Landroid/content/Intent;)V" | "(Landroid/content/Intent;Landroid/os/Bundle;)V"
            )
            && (self.descriptor_matches_type(&method.class_descriptor, "Landroid/content/Context;")
                || self.descriptor_matches_type(
                    &method.class_descriptor,
                    "Landroidx/fragment/app/Fragment;",
                ))
        {
            self.start_activity_from_intent(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if method.name == "startActivityForResult"
            && matches!(
                proto_descriptor,
                "(Landroid/content/Intent;I)V" | "(Landroid/content/Intent;ILandroid/os/Bundle;)V"
            )
            && (self.descriptor_matches_type(&method.class_descriptor, "Landroid/content/Context;")
                || self.descriptor_matches_type(
                    &method.class_descriptor,
                    "Landroidx/fragment/app/Fragment;",
                ))
        {
            let request_code = match invocation.arguments.get(2) {
                Some(DexValue::Int(code)) => *code,
                _ => 0,
            };
            self.start_activity_for_result(invocation, request_code, depth)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if method.name == "setResult"
            && matches!(proto_descriptor, "(I)V" | "(ILandroid/content/Intent;)V")
            && self.is_activity_class(&method.class_descriptor)
        {
            let result_code = match invocation.arguments.get(1) {
                Some(DexValue::Int(code)) => *code,
                _ => 0,
            };
            let result_intent = invocation.arguments.get(2).cloned();
            self.set_activity_result(result_code, result_intent);
            return Ok(Some(DexExecutionResult::Void));
        }

        if java_lang_object_equals_method(method) {
            let value = self.runtime_object_equals(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Int(value)));
        }

        Ok(None)
    }

    pub(crate) fn dispatch_post_virtual_framework_method(
        &self,
        method: &DexMethodId,
        proto_descriptor: &str,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        // cite: libcore StringBuilder.java#append
        // cite: libcore StringBuffer.java#append
        if method.name == "append"
            && matches!(
                (method.class_descriptor.as_str(), proto_descriptor),
                (
                    "Ljava/lang/StringBuilder;",
                    "(Ljava/lang/Object;)Ljava/lang/StringBuilder;"
                ) | (
                    "Ljava/lang/StringBuffer;",
                    "(Ljava/lang/Object;)Ljava/lang/StringBuffer;"
                )
            )
        {
            let value = self.append_string_builder_object(invocation, depth)?;
            return Ok(Some(DexExecutionResult::Value(value)));
        }

        if method.class_descriptor == "Ljava/lang/String;"
            && method.name == "valueOf"
            && proto_descriptor == "(Ljava/lang/Object;)Ljava/lang/String;"
        {
            if invocation.arguments.len() != 1 {
                return Err(FenestraError::new(format!(
                    "String.valueOf(Object) expected 1 argument, got {}",
                    invocation.arguments.len()
                )));
            }
            let value = self.string_value_of_object(&invocation.arguments[0], depth)?;
            return Ok(Some(DexExecutionResult::Value(DexValue::String(
                std::rc::Rc::from(value),
            ))));
        }

        if method.class_descriptor == "Ljava/util/ArrayList;"
            && method.name == "<init>"
            && proto_descriptor == "(Ljava/util/Collection;)V"
        {
            self.initialize_array_list_from_collection_iterating(invocation, depth + 1)?;
            return Ok(Some(DexExecutionResult::Void));
        }

        if let Some(result) =
            self.invoke_java_collection_equality_method(method, invocation, depth + 1)?
        {
            return Ok(Some(result));
        }

        if method.class_descriptor == "Landroid/view/inputmethod/InputConnectionWrapper;"
            && !matches!(
                (method.name.as_str(), proto_descriptor),
                ("<init>", "(Landroid/view/inputmethod/InputConnection;Z)V")
                    | ("setTarget", "(Landroid/view/inputmethod/InputConnection;)V")
            )
        {
            if let Some(result) =
                self.input_connection_wrapper_delegate(method, invocation, depth + 1)?
            {
                return Ok(Some(result));
            }
        }

        Ok(None)
    }

    pub(crate) fn dispatch_fallback_framework_method(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        // cite: libcore AbstractList.java#listIterator
        if matches!(
            method.class_descriptor.as_str(),
            "Ljava/util/List;" | "Ljava/util/AbstractList;"
        ) && method.name == "listIterator"
            && method.proto.descriptor_is("(I)Ljava/util/ListIterator;")
        {
            if let Some(value) = self.dex_backed_list_iterator_at(invocation, depth + 1)? {
                return Ok(Some(DexExecutionResult::Value(value)));
            }
        }

        // cite: libcore AbstractList.java#iterator
        if matches!(
            method.class_descriptor.as_str(),
            "Ljava/util/List;"
                | "Ljava/util/AbstractList;"
                | "Ljava/util/Collection;"
                | "Ljava/util/AbstractCollection;"
                | "Ljava/lang/Iterable;"
        ) && method.name == "iterator"
            && method.proto.descriptor_is("()Ljava/util/Iterator;")
        {
            if let Some(value) = self.dex_backed_list_iterator(invocation, depth + 1)? {
                return Ok(Some(DexExecutionResult::Value(value)));
            }
        }

        Ok(None)
    }

    fn tree_set_add_value_method(&self, method: &DexMethodId, invocation: &DexInvocation) -> bool {
        if method.name != "add" || !method.proto.descriptor_is("(Ljava/lang/Object;)Z") {
            return false;
        }

        invocation
            .arguments
            .first()
            .and_then(value_class_descriptor)
            .map(|descriptor| self.descriptor_matches_type(descriptor, "Ljava/util/TreeSet;"))
            .unwrap_or(false)
    }

    // cite: frameworks-base AdapterView.java#AdapterDataSetObserver
    // cite: androidx RecyclerView.java#RecyclerViewDataObserver
    pub(crate) fn notify_adapter_changed(&self, adapter: &DexValue, depth: usize) -> Result<bool> {
        let bound_view = self
            .framework()
            .view
            .borrow()
            .adapter_bound_view
            .get(&map_identity_key(adapter))
            .cloned();
        let Some(adapter_view) = bound_view else {
            return Ok(false);
        };
        let is_recycler = value_class_descriptor(&adapter_view).is_some_and(|desc| {
            self.descriptor_matches_type(desc, "Landroidx/recyclerview/widget/RecyclerView;")
        });
        if is_recycler {
            self.materialize_recycler_view(&adapter_view, adapter, depth)?;
        } else {
            self.materialize_adapter_view(&adapter_view, adapter, depth)?;
        }
        Ok(true)
    }

    // cite: frameworks-base ListView.java#setAdapter
    pub(crate) fn bind_adapter_view(
        &self,
        invocation: &DexInvocation,
        adapter_view: &DexValue,
        adapter: &DexValue,
        depth: usize,
    ) -> Result<()> {
        self.write_adapter_view_adapter(invocation);
        if dex_value_is_object_like(adapter) {
            self.framework()
                .view
                .borrow_mut()
                .adapter_bound_view
                .insert(map_identity_key(adapter), adapter_view.clone());
            self.materialize_adapter_view(adapter_view, adapter, depth)
        } else {
            self.clear_view_group_children(adapter_view);
            self.update_adapter_empty_status(adapter_view, true);
            Ok(())
        }
    }

    // cite: frameworks-base AdapterView.java#updateEmptyStatus
    fn update_adapter_empty_status(&self, adapter_view: &DexValue, empty: bool) {
        let Some(empty_view) =
            self.read_stored_instance_field(adapter_view, &adapter_view_empty_view_field())
        else {
            return;
        };
        let visibility = |shown: bool| DexValue::Int(if shown { 0 } else { 8 });
        self.write_stored_instance_field(&empty_view, &view_visibility_field(), visibility(empty));
        self.write_stored_instance_field(
            adapter_view,
            &view_visibility_field(),
            visibility(!empty),
        );
    }

    fn materialize_adapter_view(
        &self,
        adapter_view: &DexValue,
        adapter: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let proto = |return_type: &str, parameters: &[&str]| {
            let shorty: String = std::iter::once(type_shorty(return_type))
                .chain(parameters.iter().map(|parameter| type_shorty(parameter)))
                .collect();
            crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters
                    .iter()
                    .map(|parameter| (*parameter).to_owned())
                    .collect(),
            }
        };

        let count = match self.dispatch_object_value_method(
            adapter,
            "getCount",
            proto("I", &[]),
            Vec::new(),
            "AdapterView row count",
            depth,
        )? {
            DexValue::Int(count) => count.max(0),
            _ => 0,
        };

        self.update_adapter_empty_status(adapter_view, count == 0);
        self.clear_view_group_children(adapter_view);
        let adapter_view_id = self.view_id_from_value(adapter_view);
        if let Some(adapter_view_id) = adapter_view_id {
            self.clear_adapter_item_clicks(adapter_view_id);
        }
        let mut captured_rows = Vec::new();
        let mut item_layout_id = None;
        for position in 0..count {
            let view = self.dispatch_object_value_method(
                adapter,
                "getView",
                proto(
                    "Landroid/view/View;",
                    &["I", "Landroid/view/View;", "Landroid/view/ViewGroup;"],
                ),
                vec![
                    DexValue::Int(position),
                    DexValue::Null,
                    adapter_view.clone(),
                ],
                "AdapterView row view",
                depth,
            )?;
            if dex_value_is_object_like(&view) {
                if let Some(layout_id) = self.row_view_layout_id(&view) {
                    item_layout_id.get_or_insert(layout_id);
                    let mut row = self.capture_adapter_row(&view, layout_id)?;
                    if let Some(adapter_view_id) = adapter_view_id {
                        row.click_id = self.register_adapter_item_click(
                            adapter_view,
                            adapter_view_id,
                            position,
                        );
                    }
                    captured_rows.push(row);
                }
                self.append_view_child(adapter_view, &view);
            }
        }

        match (adapter_view_id, item_layout_id) {
            (Some(adapter_view_id), Some(item_layout_id)) if !captured_rows.is_empty() => {
                self.store_adapter_rows(DexAdapterRows {
                    adapter_view_id,
                    item_layout_id,
                    rows: captured_rows,
                });
            }
            (Some(adapter_view_id), _) => self.clear_adapter_rows(adapter_view_id),
            _ => {}
        }

        Ok(())
    }

    // cite: androidx RecyclerView.java#dispatchLayoutStep2, createViewHolder, bindViewHolder
    fn materialize_recycler_view(
        &self,
        recycler_view: &DexValue,
        adapter: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let proto = |return_type: &str, parameters: &[&str]| {
            let shorty: String = std::iter::once(type_shorty(return_type))
                .chain(parameters.iter().map(|parameter| type_shorty(parameter)))
                .collect();
            crate::dex::DexProto {
                shorty,
                return_type: return_type.to_owned(),
                parameters: parameters
                    .iter()
                    .map(|parameter| (*parameter).to_owned())
                    .collect(),
            }
        };

        let count = match self.dispatch_object_value_method(
            adapter,
            "getItemCount",
            proto("I", &[]),
            Vec::new(),
            "RecyclerView adapter item count",
            depth,
        )? {
            DexValue::Int(count) => count.max(0),
            _ => 0,
        };

        self.clear_view_group_children(recycler_view);
        let adapter_view_id = self.view_id_from_value(recycler_view);
        if let Some(adapter_view_id) = adapter_view_id {
            self.clear_adapter_item_clicks(adapter_view_id);
        }

        let item_view_field = DexFieldId {
            class_descriptor: "Landroidx/recyclerview/widget/RecyclerView$ViewHolder;".to_owned(),
            type_descriptor: "Landroid/view/View;".to_owned(),
            name: "itemView".to_owned(),
        };

        let mut captured_rows = Vec::new();
        let mut item_layout_id = None;
        for position in 0..count {
            let view_type = match self.dispatch_object_value_method(
                adapter,
                "getItemViewType",
                proto("I", &["I"]),
                vec![DexValue::Int(position)],
                "RecyclerView item view type",
                depth,
            ) {
                Ok(DexValue::Int(vt)) => vt,
                _ => 0,
            };

            let holder = self.dispatch_object_value_method(
                adapter,
                "onCreateViewHolder",
                proto(
                    "Landroidx/recyclerview/widget/RecyclerView$ViewHolder;",
                    &["Landroid/view/ViewGroup;", "I"],
                ),
                vec![recycler_view.clone(), DexValue::Int(view_type)],
                "RecyclerView createViewHolder",
                depth,
            )?;
            if !dex_value_is_object_like(&holder) {
                continue;
            }
            let _ = self.dispatch_object_value_method(
                adapter,
                "onBindViewHolder",
                proto(
                    "V",
                    &[
                        "Landroidx/recyclerview/widget/RecyclerView$ViewHolder;",
                        "I",
                    ],
                ),
                vec![holder.clone(), DexValue::Int(position)],
                "RecyclerView bindViewHolder",
                depth,
            )?;

            let item_view = self
                .read_stored_instance_field(&holder, &item_view_field)
                .or_else(|| {
                    value_class_descriptor(&holder).and_then(|desc| {
                        self.read_stored_instance_field(
                            &holder,
                            &DexFieldId {
                                class_descriptor: desc.to_owned(),
                                type_descriptor: "Landroid/view/View;".to_owned(),
                                name: "itemView".to_owned(),
                            },
                        )
                    })
                });
            let Some(item_view) = item_view else {
                continue;
            };
            if dex_value_is_object_like(&item_view) {
                if let Some(layout_id) = self.row_view_layout_id(&item_view) {
                    item_layout_id.get_or_insert(layout_id);
                    let mut row = self.capture_adapter_row(&item_view, layout_id)?;
                    if let Some(adapter_view_id) = adapter_view_id {
                        row.click_id = self.register_adapter_item_click(
                            recycler_view,
                            adapter_view_id,
                            position,
                        );
                    }
                    captured_rows.push(row);
                }
            }
        }

        crate::trace::event(
            "ui",
            format!(
                "materialize_recycler_view view_id={adapter_view_id:?} count={count} item_layout_id={item_layout_id:?} rows={}",
                captured_rows.len()
            ),
        );

        // cite: androidx PreferenceGroupAdapter.java#PreferenceGroupAdapter
        let is_preference_group_adapter = self.adapter_adapts_preference_group(adapter);

        match (adapter_view_id, item_layout_id) {
            (Some(adapter_view_id), Some(item_layout_id))
                if !captured_rows.is_empty() && !is_preference_group_adapter =>
            {
                self.store_adapter_rows(DexAdapterRows {
                    adapter_view_id,
                    item_layout_id,
                    rows: captured_rows,
                });
            }
            (Some(adapter_view_id), _) => self.clear_adapter_rows(adapter_view_id),
            _ => {}
        }

        Ok(())
    }

    fn append_string_builder_object(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<DexValue> {
        if invocation.arguments.len() != 2 {
            return Err(FenestraError::new(format!(
                "StringBuilder.append(Object) expected 2 arguments, got {}",
                invocation.arguments.len()
            )));
        }

        let builder = invocation.arguments[0].clone();
        let appended = self.string_value_of_object(&invocation.arguments[1], depth)?;

        self.append_string_builder_text(builder, &appended)
            .ok_or_else(|| {
                FenestraError::new("StringBuilder.append(Object) could not append to builder state")
            })
    }

    pub(crate) fn string_value_of_object(&self, value: &DexValue, depth: usize) -> Result<String> {
        match value {
            DexValue::String(value) => return Ok(value.clone().to_string()),
            DexValue::Null | DexValue::Int(0) => return Ok("null".to_owned()),
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized | DexValue::Int(_) | DexValue::Long(_) | DexValue::Float(_) => {
                return Err(FenestraError::new(format!(
                    "StringBuilder.append(Object) requires an object-like value\nargument: {value}"
                )));
            }
        }

        if let Some(result) = self.invoke_virtual_to_string(value, depth)? {
            return self.string_from_to_string_result(value, result);
        }

        self.object_value_to_string(value).ok_or_else(|| {
            FenestraError::new(format!(
                "StringBuilder.append(Object) could not stringify object\nargument: {value}"
            ))
        })
    }

    fn string_from_to_string_result(
        &self,
        receiver: &DexValue,
        result: DexExecutionResult,
    ) -> Result<String> {
        match result {
            DexExecutionResult::Value(DexValue::String(value)) => Ok(value.to_string()),
            DexExecutionResult::Value(DexValue::Null) => Ok("null".to_owned()),
            DexExecutionResult::Value(value) => self
                .char_sequence_text(&value)
                .or_else(|| self.object_value_to_string(&value))
                .ok_or_else(|| {
                    FenestraError::new(format!(
                        "Object.toString returned a non-string value\nreceiver: {receiver}\nvalue: {value}"
                    ))
                }),
            DexExecutionResult::Int(value) => self
                .object_value_to_string(&DexValue::Int(value))
                .ok_or_else(|| {
                    FenestraError::new(format!(
                        "Object.toString returned a non-string value\nreceiver: {receiver}\nvalue: {value}"
                    ))
                }),
            DexExecutionResult::Void => Err(FenestraError::new(format!(
                "Object.toString returned void\nreceiver: {receiver}"
            ))),
            DexExecutionResult::Throw(exception) => Err(FenestraError::new(format!(
                "Object.toString threw while appending to StringBuilder\nreceiver: {receiver}\nexception: {exception}"
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "Object.toString parked while appending to StringBuilder\nreceiver: {receiver}"
                )))
            }
        }
    }

    // cite: frameworks-base Dialog.java#show, dispatchOnCreate, onStart
    // cite: frameworks-base WindowManagerGlobal.java#addView
    fn dispatch_dialog_lifecycle_method(
        &self,
        dialog: &DexValue,
        method_name: &str,
        proto_descriptor: &str,
        depth: usize,
    ) -> Result<()> {
        let Some(class_descriptor) = value_class_descriptor(dialog) else {
            return Ok(());
        };
        let (shorty, return_type, parameters) = match proto_descriptor {
            "()V" => ("V".to_owned(), "V".to_owned(), Vec::new()),
            "(Landroid/os/Bundle;)V" => (
                "VL".to_owned(),
                "V".to_owned(),
                vec!["Landroid/os/Bundle;".to_owned()],
            ),
            _ => return Ok(()),
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty,
                return_type,
                parameters,
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(());
        };

        let arguments: Vec<DexValue> = match proto_descriptor {
            "(Landroid/os/Bundle;)V" => vec![dialog.clone(), DexValue::Null],
            _ => vec![dialog.clone()],
        };
        let result = self.execute_method(None, &resolved, Some(&arguments), depth + 1)?;

        match result {
            DexExecutionResult::Void => Ok(()),
            DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_)
            | DexExecutionResult::Throw(_) => Err(FenestraError::new(format!(
                "Dialog lifecycle method did not return void\nmethod: {}\nresult: {result}",
                resolved.method.display_signature()
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "Dialog lifecycle method did not return void\nmethod: {}\nresult: parked",
                    resolved.method.display_signature()
                )))
            }
        }
    }

    pub(crate) fn dialog_show_runtime_view(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<()> {
        // cite: frameworks-base Dialog.java#show
        let dialog = invocation.arguments[0].clone();
        let lifecycle = self
            .dispatch_dialog_lifecycle_method(&dialog, "onCreate", "(Landroid/os/Bundle;)V", depth)
            .and_then(|()| self.dispatch_dialog_lifecycle_method(&dialog, "onStart", "()V", depth));
        if lifecycle.is_err() {
            self.dialog_show_with_overlay(invocation, true)
                .ok_or_else(|| FenestraError::new("Dialog.show() received invalid arguments"))?;
            return Ok(());
        }

        let content_view = self.dialog_content_view(invocation);
        let is_runtime_view_content = content_view
            .as_ref()
            .filter(|view| matches!(view, DexValue::Object(_)))
            .and_then(value_class_descriptor)
            .is_some_and(|desc| self.load_class(desc).is_some());

        self.dialog_show_with_overlay(invocation, !is_runtime_view_content)
            .ok_or_else(|| FenestraError::new("Dialog.show() received invalid arguments"))?;

        if !is_runtime_view_content {
            return Ok(());
        }
        let Some(content_view) = content_view else {
            return Ok(());
        };

        let was_attached = self.view_value_is_attached_to_window(&content_view);
        self.register_runtime_view_root(&content_view);

        if !was_attached && self.view_value_is_attached_to_window(&content_view) {
            self.dispatch_view_attached_to_window(&content_view, depth)?;
        }

        Ok(())
    }

    // cite: frameworks-base Dialog.java#dismiss, dismissDialog
    pub(crate) fn dialog_dismiss_runtime_view(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<()> {
        if invocation.arguments.is_empty() {
            return Err(FenestraError::new(
                "Dialog.dismiss() expected a receiver argument",
            ));
        }
        let dialog = invocation.arguments[0].clone();
        let dialog_key = map_identity_key(&dialog);
        let has_window = self
            .framework()
            .window
            .borrow()
            .window_key_for_dialog(&dialog_key)
            .is_some();
        if self.dialog_is_showing(invocation) == Some(0) && !has_window {
            return Ok(());
        }

        self.dispatch_dialog_lifecycle_method(&dialog, "onStop", "()V", depth)?;

        let content_view = self.dialog_content_view(invocation);
        self.dialog_dismiss(invocation, content_view.as_ref())
            .ok_or_else(|| FenestraError::new("Dialog.dismiss() received invalid arguments"))?;

        if let Some(listener) = self.dialog_on_dismiss_listener(&dialog) {
            if dex_value_is_object_like(&listener) {
                let Some(class_descriptor) = value_class_descriptor(&listener) else {
                    return Ok(());
                };
                let method = DexMethodId {
                    class_descriptor: class_descriptor.to_owned(),
                    name: "onDismiss".to_owned(),
                    proto: crate::dex::DexProto {
                        shorty: "VL".to_owned(),
                        return_type: "V".to_owned(),
                        parameters: vec!["Landroid/content/DialogInterface;".to_owned()],
                    },
                };
                if let Some(resolved) =
                    self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
                {
                    let result =
                        self.execute_method(None, &resolved, Some(&[listener, dialog]), depth + 1)?;
                    match result {
                        DexExecutionResult::Void => {}
                        DexExecutionResult::Parked(execution) => {
                            self.discard_parked_execution(&execution);
                            return Err(FenestraError::new(
                                "Dialog.OnDismissListener parked without a guest-thread scheduler",
                            ));
                        }
                        result => {
                            return Err(FenestraError::new(format!(
                                "Dialog.OnDismissListener did not complete normally\nresult: {result}"
                            )));
                        }
                    }
                }
            }
        }

        Ok(())
    }

    // cite: frameworks-base Dialog.java#cancel
    pub(crate) fn dialog_cancel_runtime_view(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<()> {
        if invocation.arguments.is_empty() {
            return Err(FenestraError::new(
                "Dialog.cancel() expected a receiver argument",
            ));
        }
        let dialog = invocation.arguments[0].clone();
        if let Some(listener) = self.dialog_on_cancel_listener(&dialog) {
            if dex_value_is_object_like(&listener) {
                if let Some(class_descriptor) = value_class_descriptor(&listener) {
                    let method = DexMethodId {
                        class_descriptor: class_descriptor.to_owned(),
                        name: "onCancel".to_owned(),
                        proto: crate::dex::DexProto {
                            shorty: "VL".to_owned(),
                            return_type: "V".to_owned(),
                            parameters: vec!["Landroid/content/DialogInterface;".to_owned()],
                        },
                    };
                    if let Some(resolved) =
                        self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
                    {
                        let result = self.execute_method(
                            None,
                            &resolved,
                            Some(&[listener, dialog]),
                            depth + 1,
                        )?;
                        match result {
                            DexExecutionResult::Void => {}
                            DexExecutionResult::Parked(execution) => {
                                self.discard_parked_execution(&execution);
                                return Err(FenestraError::new(
                                    "Dialog.OnCancelListener parked without a guest-thread scheduler",
                                ));
                            }
                            result => {
                                return Err(FenestraError::new(format!(
                                    "Dialog.OnCancelListener did not complete normally\nresult: {result}"
                                )));
                            }
                        }
                    }
                }
            }
        }
        self.dialog_dismiss_runtime_view(invocation, depth)
    }

    fn activity_set_content_view_runtime_view(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<()> {
        let Some(view) = invocation.arguments.get(1).cloned() else {
            return Err(FenestraError::new(format!(
                "Activity.setContentView(View) expected a view argument, got {} arguments",
                invocation.arguments.len()
            )));
        };
        let was_attached = self.view_value_is_attached_to_window(&view);

        self.activity_set_content_view(invocation).ok_or_else(|| {
            FenestraError::new("Activity.setContentView(View) received invalid arguments")
        })?;

        if !was_attached && self.view_value_is_attached_to_window(&view) {
            self.dispatch_view_attached_to_window(&view, depth)?;
        }

        Ok(())
    }

    fn view_group_add_view_runtime_child(
        &self,
        method: &DexMethodId,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<()> {
        let Some(child) = invocation.arguments.get(1).cloned() else {
            return Err(FenestraError::new(format!(
                "ViewGroup.addView expected a child view argument, got {} arguments",
                invocation.arguments.len()
            )));
        };
        let was_attached = self.view_value_is_attached_to_window(&child);
        let stored = match method.proto.descriptor().as_str() {
            "(Landroid/view/View;)V" => self.view_group_add_view(invocation),
            "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V" => {
                self.view_group_add_view_with_layout_params(invocation)
            }
            "(Landroid/view/View;I)V" => self.view_group_add_view_at_index(invocation, false),
            "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;)V" => {
                self.view_group_add_view_at_index(invocation, true)
            }
            descriptor => {
                return Err(FenestraError::new(format!(
                    "unsupported ViewGroup.addView descriptor in attach dispatch: {descriptor}"
                )));
            }
        };

        stored.ok_or_else(|| FenestraError::new("ViewGroup.addView received invalid arguments"))?;

        if !was_attached && self.view_value_is_attached_to_window(&child) {
            self.dispatch_view_attached_to_window(&child, depth)?;
        }

        Ok(())
    }

    fn view_group_remove_all_views_checked(&self, invocation: &DexInvocation) -> Result<()> {
        self.view_group_remove_all_views(invocation).ok_or_else(|| {
            FenestraError::new("ViewGroup.removeAllViews received invalid arguments")
        })
    }

    fn view_group_draw_child(&self, invocation: &DexInvocation, depth: usize) -> Result<i32> {
        if !matches!(invocation.arguments.len(), 4 | 5) {
            return Err(FenestraError::new(format!(
                "ViewGroup.drawChild expected receiver, Canvas, child View, and drawing time; got {} arguments",
                invocation.arguments.len()
            )));
        }

        let canvas = &invocation.arguments[1];
        let child = &invocation.arguments[2];
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(canvas)
            || !dex_value_is_object_like(child)
        {
            return Err(FenestraError::new(format!(
                "ViewGroup.drawChild requires object-backed receiver, Canvas, and child View\nreceiver: {}\ncanvas: {}\nchild: {}",
                invocation.arguments[0], canvas, child
            )));
        }

        self.dispatch_runtime_view_draw(child, canvas, depth + 1)?;

        Ok(1)
    }
}

fn type_shorty(type_descriptor: &str) -> char {
    match type_descriptor.chars().next() {
        Some('L') | Some('[') => 'L',
        Some(code) => code,
        None => 'V',
    }
}

fn java_lang_object_equals_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Ljava/lang/Object;"
        && method.name == "equals"
        && method.proto.descriptor_is("(Ljava/lang/Object;)Z")
}

fn activity_set_content_view_runtime_view_method(method: &DexMethodId) -> bool {
    matches!(
        method.class_descriptor.as_str(),
        "Landroid/app/Activity;" | "Landroidx/appcompat/app/AppCompatDelegate;"
    ) && method.name == "setContentView"
        && matches!(
            method.proto.descriptor().as_str(),
            "(Landroid/view/View;)V"
                | "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"
        )
}

fn adapter_view_set_adapter_method(method: &DexMethodId) -> bool {
    matches!(
        method.class_descriptor.as_str(),
        "Landroid/widget/AdapterView;"
            | "Landroid/widget/AbsListView;"
            | "Landroid/widget/ListView;"
            | "Landroid/widget/GridView;"
    ) && method.name == "setAdapter"
        && matches!(
            method.proto.descriptor().as_str(),
            "(Landroid/widget/ListAdapter;)V"
        )
}

fn view_group_add_view_runtime_child_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Landroid/view/ViewGroup;"
        && method.name == "addView"
        && matches!(
            method.proto.descriptor().as_str(),
            "(Landroid/view/View;)V"
                | "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"
                | "(Landroid/view/View;I)V"
                | "(Landroid/view/View;ILandroid/view/ViewGroup$LayoutParams;)V"
        )
}

fn view_group_remove_all_views_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Landroid/view/ViewGroup;"
        && method.name == "removeAllViews"
        && method.proto.descriptor_is("()V")
}

fn view_group_draw_child_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Landroid/view/ViewGroup;"
        && method.name == "drawChild"
        && method
            .proto
            .descriptor_is("(Landroid/graphics/Canvas;Landroid/view/View;J)Z")
}

fn arrays_sort_object_range_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Ljava/util/Arrays;"
        && method.name == "sort"
        && method
            .proto
            .descriptor_is("([Ljava/lang/Object;IILjava/util/Comparator;)V")
}

fn arrays_sort_object_with_comparator_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Ljava/util/Arrays;"
        && method.name == "sort"
        && method
            .proto
            .descriptor_is("([Ljava/lang/Object;Ljava/util/Comparator;)V")
}

fn collections_sort_list_with_comparator_method(method: &DexMethodId) -> bool {
    method.class_descriptor == "Ljava/util/Collections;"
        && method.name == "sort"
        && method
            .proto
            .descriptor_is("(Ljava/util/List;Ljava/util/Comparator;)V")
}
