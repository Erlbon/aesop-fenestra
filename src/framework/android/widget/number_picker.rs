use crate::framework::prelude::*;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

pub(crate) const STEP_LISTENER: &str = "Landroid/widget/NumberPicker$1;";

// cite: frameworks-base NumberPicker.java#NumberPicker
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/widget/NumberPicker;",
        superclass: Some("Landroid/widget/LinearLayout;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;)V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;)V",
                handler: init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Landroid/util/AttributeSet;I)V",
                handler: init,
            },
            // cite: frameworks-base NumberPicker.java#setMinValue
            MethodSpec {
                name: "setMinValue",
                proto: "(I)V",
                handler: set_min_value,
            },
            // cite: frameworks-base NumberPicker.java#setMaxValue
            MethodSpec {
                name: "setMaxValue",
                proto: "(I)V",
                handler: set_max_value,
            },
            // cite: frameworks-base NumberPicker.java#setValue
            MethodSpec {
                name: "setValue",
                proto: "(I)V",
                handler: set_value,
            },
            // cite: frameworks-base NumberPicker.java#getValue
            MethodSpec {
                name: "getValue",
                proto: "()I",
                handler: get_value,
            },
            // cite: frameworks-base NumberPicker.java#getMinValue
            MethodSpec {
                name: "getMinValue",
                proto: "()I",
                handler: get_min_value,
            },
            // cite: frameworks-base NumberPicker.java#getMaxValue
            MethodSpec {
                name: "getMaxValue",
                proto: "()I",
                handler: get_max_value,
            },
            // cite: frameworks-base NumberPicker.java#setWrapSelectorWheel
            MethodSpec {
                name: "setWrapSelectorWheel",
                proto: "(Z)V",
                handler: set_wrap_selector_wheel,
            },
            // cite: frameworks-base NumberPicker.java#setFormatter
            MethodSpec {
                name: "setFormatter",
                proto: "(Landroid/widget/NumberPicker$Formatter;)V",
                handler: set_formatter,
            },
            // cite: frameworks-base NumberPicker.java#setOnValueChangedListener
            MethodSpec {
                name: "setOnValueChangedListener",
                proto: "(Landroid/widget/NumberPicker$OnValueChangeListener;)V",
                handler: set_on_value_changed_listener,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: STEP_LISTENER,
        superclass: None,
        interfaces: &["Landroid/view/View$OnClickListener;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/widget/NumberPicker;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    fn number_picker_int(&self, picker: &DexValue, name: &str) -> i32 {
        match self.read_stored_instance_field(picker, &field(name, "I")) {
            Some(DexValue::Int(value)) => value,
            _ => 0,
        }
    }

    // cite: frameworks-base NumberPicker.java#setWrapSelectorWheel, isWrappingAllowed
    fn number_picker_wraps(&self, picker: &DexValue) -> bool {
        let range = self.number_picker_int(picker, "mMaxValue")
            - self.number_picker_int(picker, "mMinValue");
        let preferred = !matches!(
            self.read_stored_instance_field(picker, &field("mWrapSelectorWheelPreferred", "Z")),
            Some(DexValue::Int(0))
        );
        preferred && range >= 3
    }

    // cite: frameworks-base NumberPicker.java#getWrappedSelectorIndex, setValueInternal
    fn number_picker_neighbour(&self, picker: &DexValue, value: i32) -> Option<i32> {
        let min = self.number_picker_int(picker, "mMinValue");
        let max = self.number_picker_int(picker, "mMaxValue");
        if (min..=max).contains(&value) {
            Some(value)
        } else if self.number_picker_wraps(picker) {
            Some(if value > max { min } else { max })
        } else {
            None
        }
    }

    // cite: frameworks-base NumberPicker.java#formatNumber
    fn number_picker_label(&self, picker: &DexValue, value: i32, depth: usize) -> Result<String> {
        let formatter = self
            .read_stored_instance_field(picker, &field("mFormatter", "Ljava/lang/Object;"))
            .filter(dex_value_is_object_like);
        let Some(formatter) = formatter else {
            return Ok(value.to_string());
        };
        let proto = crate::dex::DexProto {
            shorty: "LI".to_owned(),
            return_type: "Ljava/lang/String;".to_owned(),
            parameters: vec!["I".to_owned()],
        };
        let label = self.dispatch_object_value_method(
            &formatter,
            "format",
            proto,
            vec![DexValue::Int(value)],
            "NumberPicker formatter",
            depth,
        )?;
        Ok(self.char_sequence_text(&label).unwrap_or_default())
    }

    // cite: frameworks-base NumberPicker.java#initializeSelectorWheelIndices, updateInputTextView
    fn refresh_number_picker(&self, picker: &DexValue, depth: usize) -> Result<()> {
        let children = self
            .framework()
            .view
            .borrow()
            .view_group_children
            .get(&map_identity_key(picker))
            .cloned()
            .unwrap_or_default();
        let value = self.number_picker_int(picker, "mValue");
        for (child, offset) in children.iter().zip([-1, 0, 1]) {
            let label = match self.number_picker_neighbour(picker, value + offset) {
                Some(shown) => self.number_picker_label(picker, shown, depth)?,
                None => String::new(),
            };
            crate::input_dispatcher::write_view_text_string(self, child, &label);
        }
        Ok(())
    }

    // cite: frameworks-base NumberPicker.java#NumberPicker
    // cite: frameworks-base LayoutInflater.java#rInflate
    fn add_number_picker_child(
        &self,
        picker: &DexValue,
        child: &DexValue,
        depth: usize,
    ) -> Result<()> {
        let proto = crate::dex::DexProto {
            shorty: "VL".to_owned(),
            return_type: "V".to_owned(),
            parameters: vec!["Landroid/view/View;".to_owned()],
        };
        let Some(class_descriptor) = value_class_descriptor(picker) else {
            return Ok(());
        };
        let add_view = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: "addView".to_owned(),
            proto: proto.clone(),
        };
        if self
            .resolve_exact_method_in_class_hierarchy(class_descriptor, &add_view)?
            .is_some()
        {
            self.dispatch_optional_object_void_method(
                picker,
                "addView",
                proto,
                vec![child.clone()],
                depth,
            )
        } else {
            self.append_view_child(picker, child);
            Ok(())
        }
    }

    // cite: frameworks-base NumberPicker.java#changeValueByOne, notifyChange
    pub(crate) fn step_number_picker(&self, listener: &DexValue, depth: usize) -> Result<()> {
        let Some(picker) = self.read_stored_instance_field(listener, &field("mPicker", "V")) else {
            return Ok(());
        };
        let step = self.number_picker_int(listener, "mStep");
        let old = self.number_picker_int(&picker, "mValue");
        let Some(new) = self.number_picker_neighbour(&picker, old + step) else {
            return Ok(());
        };
        self.write_stored_instance_field(&picker, &field("mValue", "I"), DexValue::Int(new));
        self.refresh_number_picker(&picker, depth)?;
        let observer = self
            .read_stored_instance_field(
                &picker,
                &field("mOnValueChangeListener", "Ljava/lang/Object;"),
            )
            .filter(dex_value_is_object_like);
        if let Some(observer) = observer {
            self.dispatch_optional_object_void_method(
                &observer,
                "onValueChange",
                crate::dex::DexProto {
                    shorty: "VLII".to_owned(),
                    return_type: "V".to_owned(),
                    parameters: vec![
                        "Landroid/widget/NumberPicker;".to_owned(),
                        "I".to_owned(),
                        "I".to_owned(),
                    ],
                },
                vec![picker, DexValue::Int(old), DexValue::Int(new)],
                depth,
            )?;
        }
        Ok(())
    }
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(picker) = invocation.arguments.first().cloned() else {
        return Ok(None);
    };
    for (class, step) in [
        ("Landroid/widget/TextView;", Some(-1)),
        ("Landroid/widget/EditText;", None),
        ("Landroid/widget/TextView;", Some(1)),
    ] {
        let child = call.alloc_object(class);
        call.vm()
            .add_number_picker_child(&picker, &child, call.depth() + 1)?;
        if let Some(step) = step {
            let listener = call.alloc_object(STEP_LISTENER);
            call.write_field(&listener, &field("mPicker", "V"), picker.clone());
            call.write_field(&listener, &field("mStep", "I"), DexValue::Int(step));
            let bind = DexInvocation {
                arguments: smallvec::smallvec![child, listener],
                ..invocation.clone()
            };
            if call.vm().write_view_click_listener(&bind).is_none() {
                return Ok(None);
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

fn store_and_refresh(
    call: &mut FrameworkCall<'_>,
    update: impl FnOnce(i32, i32, i32, i32) -> (i32, i32, i32),
) -> Result<Option<DexExecutionResult>> {
    let Some([picker, DexValue::Int(argument)]) = call.args() else {
        return Ok(None);
    };
    let (picker, argument) = (picker.clone(), *argument);
    let vm = call.vm();
    let (min, max, value) = update(
        argument,
        vm.number_picker_int(&picker, "mMinValue"),
        vm.number_picker_int(&picker, "mMaxValue"),
        vm.number_picker_int(&picker, "mValue"),
    );
    for (name, stored) in [("mMinValue", min), ("mMaxValue", max), ("mValue", value)] {
        call.write_field(&picker, &field(name, "I"), DexValue::Int(stored));
    }
    call.vm().refresh_number_picker(&picker, call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base NumberPicker.java#setMinValue
fn set_min_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store_and_refresh(call, |new, _, max, value| (new, max, value.max(new)))
}

// cite: frameworks-base NumberPicker.java#setMaxValue
fn set_max_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store_and_refresh(call, |new, min, _, value| (min, new, value.min(new)))
}

// cite: frameworks-base NumberPicker.java#setValueInternal
fn set_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store_and_refresh(call, |new, min, max, _| (min, max, new.min(max).max(min)))
}

fn read_int(call: &mut FrameworkCall<'_>, name: &str) -> Result<Option<DexExecutionResult>> {
    let Some(picker) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(
        call.vm().number_picker_int(&picker, name),
    )))
}

fn get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_int(call, "mValue")
}

fn get_min_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_int(call, "mMinValue")
}

fn get_max_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    read_int(call, "mMaxValue")
}

fn store(
    call: &mut FrameworkCall<'_>,
    name: &str,
    type_descriptor: &str,
) -> Result<Option<DexExecutionResult>> {
    let Some([picker, argument]) = call.args() else {
        return Ok(None);
    };
    let (picker, argument) = (picker.clone(), argument.clone());
    call.write_field(&picker, &field(name, type_descriptor), argument);
    call.vm().refresh_number_picker(&picker, call.depth() + 1)?;
    Ok(Some(DexExecutionResult::Void))
}

fn set_wrap_selector_wheel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store(call, "mWrapSelectorWheelPreferred", "Z")
}

fn set_formatter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    store(call, "mFormatter", "Ljava/lang/Object;")
}

fn set_on_value_changed_listener(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    store(call, "mOnValueChangeListener", "Ljava/lang/Object;")
}
