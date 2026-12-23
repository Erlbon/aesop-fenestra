use crate::framework::android::view::impls::helpers::{
    adapter_view_adapter_field, adapter_view_selected_position_field,
};
use crate::framework::prelude::*;
use crate::framework::state::{RuntimeDialogItem, RuntimeDialogItemAction, RuntimeDialogOverlay};

pub(crate) const DROP_DOWN_LISTENER: &str = "Landroid/widget/Spinner$1;";

impl dyn FrameworkVm + '_ {
    fn spinner_adapter(&self, spinner: &DexValue) -> Option<DexValue> {
        self.read_stored_instance_field(spinner, &adapter_view_adapter_field())
            .filter(dex_value_is_object_like)
    }

    pub(crate) fn spinner_item_count(&self, adapter: &DexValue, depth: usize) -> Result<i32> {
        let proto = crate::dex::DexProto {
            shorty: "I".to_owned(),
            return_type: "I".to_owned(),
            parameters: Vec::new(),
        };
        let count = self.dispatch_object_value_method(
            adapter,
            "getCount",
            proto,
            Vec::new(),
            "Spinner item count",
            depth,
        )?;
        Ok(match count {
            DexValue::Int(count) => count.max(0),
            _ => 0,
        })
    }

    // cite: frameworks-base AdapterView.java#getSelectedItem
    pub(crate) fn spinner_item(
        &self,
        adapter: &DexValue,
        position: i32,
        depth: usize,
    ) -> Result<DexValue> {
        let proto = crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: vec!["I".to_owned()],
        };
        self.dispatch_object_value_method(
            adapter,
            "getItem",
            proto,
            vec![DexValue::Int(position)],
            "Spinner item",
            depth,
        )
    }

    // cite: frameworks-base Spinner.java#layout, makeView
    pub(crate) fn show_spinner_selection(&self, spinner: &DexValue, depth: usize) -> Result<()> {
        let Some(adapter) = self.spinner_adapter(spinner) else {
            return Ok(());
        };
        self.clear_view_group_children(spinner);
        let count = self.spinner_item_count(&adapter, depth)?;
        if count == 0 {
            return Ok(());
        }
        let position = match self
            .read_stored_instance_field(spinner, &adapter_view_selected_position_field())
        {
            Some(DexValue::Int(position)) => position.clamp(0, count - 1),
            _ => 0,
        };
        self.write_stored_instance_field(
            spinner,
            &adapter_view_selected_position_field(),
            DexValue::Int(position),
        );
        let proto = crate::dex::DexProto {
            shorty: "LILL".to_owned(),
            return_type: "Landroid/view/View;".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Landroid/view/View;".to_owned(),
                "Landroid/view/ViewGroup;".to_owned(),
            ],
        };
        let view = self.dispatch_object_value_method(
            &adapter,
            "getView",
            proto,
            vec![DexValue::Int(position), DexValue::Null, spinner.clone()],
            "Spinner selected view",
            depth,
        )?;
        let text = self
            .read_stored_instance_field(&view, &text_view_text_field())
            .and_then(|value| self.char_sequence_text(&value));
        if let Some(text) = text {
            let shown = self.allocate_object("Landroid/widget/TextView;".to_owned());
            crate::input_dispatcher::write_view_text_string(self, &shown, &text);
            self.append_view_child(spinner, &shown);
            let bind = DexInvocation {
                kind: DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: smallvec::smallvec![
                    shown,
                    self.allocate_object(DROP_DOWN_LISTENER.to_owned())
                ],
            };
            self.write_view_click_listener(&bind)
                .ok_or_else(|| WinedroidError::new("Spinner could not bind its click listener"))?;
        }
        Ok(())
    }

    // cite: frameworks-base Spinner.java#performClick, DialogPopup
    pub(crate) fn open_spinner_choices(&self, shown: &DexValue, depth: usize) -> Result<()> {
        let Some(spinner) = self
            .framework()
            .view
            .borrow()
            .view_parents
            .get(&map_identity_key(shown))
            .cloned()
        else {
            return Ok(());
        };
        let spinner = &spinner;
        let Some(adapter) = self.spinner_adapter(spinner) else {
            return Ok(());
        };
        let selected =
            self.read_stored_instance_field(spinner, &adapter_view_selected_position_field());
        let mut items = Vec::new();
        for position in 0..self.spinner_item_count(&adapter, depth)? {
            let item = self.spinner_item(&adapter, position, depth)?;
            let text = match self.char_sequence_text(&item) {
                Some(text) => text,
                None => self.string_value_of_object(&item, depth + 1)?,
            };
            items.push(RuntimeDialogItem {
                text,
                enabled: true,
                selected: selected == Some(DexValue::Int(position)),
                action: RuntimeDialogItemAction::SpinnerSelection {
                    spinner: spinner.clone(),
                    position,
                },
            });
        }
        let dialog_key = format!("spinner-choices:{}", map_identity_key(spinner));
        let mut app = self.framework().app.borrow_mut();
        app.active_dialog_overlays
            .retain(|dialog| dialog.dialog_key != dialog_key);
        app.active_dialog_overlays.push(RuntimeDialogOverlay {
            dialog_key,
            title: None,
            content_layouts: Vec::new(),
            items,
            buttons: Vec::new(),
            input_value: None,
        });
        Ok(())
    }
}
