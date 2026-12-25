use crate::framework::android::os::handler::thread_looper_field;
use crate::framework::android::os::message_pool;
use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn initialize_weak_reference(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let value = invocation.arguments[1].clone();

        self.framework()
            .collections
            .borrow_mut()
            .weak_reference_values
            .insert_value(&invocation.arguments[0], value);

        Some(())
    }

    pub(crate) fn initialize_weak_reference_with_queue(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !matches!(
            invocation.arguments[2],
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::Null
        ) {
            return None;
        }

        let weak_reference_invocation = DexInvocation {
            arguments: smallvec::smallvec![
                invocation.arguments[0].clone(),
                invocation.arguments[1].clone(),
            ],
            ..invocation.clone()
        };

        self.initialize_weak_reference(&weak_reference_invocation)
    }

    // cite: libcore Reference.java#clear
    pub(crate) fn weak_reference_clear(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.framework()
            .collections
            .borrow_mut()
            .weak_reference_values
            .insert_value(&invocation.arguments[0], DexValue::Null);

        Some(())
    }

    // cite: libcore Reference.java#get
    pub(crate) fn weak_reference_get(
        &self,
        invocation: Option<&DexInvocation>,
    ) -> Option<DexValue> {
        let Some(invocation) = invocation else {
            return Some(DexValue::Null);
        };

        if invocation.arguments.len() != 1 {
            return None;
        }

        Some(
            self.framework()
                .collections
                .borrow()
                .weak_reference_values
                .get_value(&invocation.arguments[0])
                .cloned()
                .unwrap_or(DexValue::Null),
        )
    }

    pub(crate) fn initialize_handler(&self, invocation: &DexInvocation) -> Option<()> {
        let handler_key = map_identity_key(&invocation.arguments[0]);
        let looper = match invocation.arguments.as_slice() {
            [_handler] => self.current_looper(),
            [_handler, DexValue::Object(_) | DexValue::Reference(_)] => {
                invocation.arguments[1].clone()
            }
            _ => return None,
        };

        self.set_handler_looper(handler_key, looper);

        Some(())
    }

    // cite: frameworks-base Looper.java#myLooper, getMainLooper
    pub(crate) fn looper_of_thread(&self, thread: &DexValue) -> Option<DexValue> {
        if matches!(thread, DexValue::Reference(name) if name.as_ref() == "Ljava/lang/Thread;:main")
        {
            return Some(DexValue::Reference(std::rc::Rc::from(
                "Landroid/os/Looper;:main",
            )));
        }
        self.read_stored_instance_field(thread, &thread_looper_field())
    }

    pub(crate) fn current_looper(&self) -> DexValue {
        self.looper_of_thread(&self.current_guest_thread())
            .unwrap_or(DexValue::Reference(std::rc::Rc::from(
                "Landroid/os/Looper;:main",
            )))
    }

    pub(crate) fn create_async_handler(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let looper = match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[0].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        Some(self.create_handler_for_looper(looper))
    }

    pub(crate) fn create_handler_for_looper(&self, looper: DexValue) -> DexValue {
        let handler = self.allocate_object("Landroid/os/Handler;".to_owned());
        let handler_key = map_identity_key(&handler);

        self.set_handler_looper(handler_key, looper);

        handler
    }

    pub(crate) fn handler_looper(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);

        Some(
            self.vm_handler_looper(&handler_key)
                .unwrap_or(DexValue::Reference(std::rc::Rc::from(
                    "Landroid/os/Looper;:main",
                ))),
        )
    }

    pub(crate) fn post_handler_runnable(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.vm_post_handler_runnable(handler_key, runnable, 0, false);

        Some(())
    }

    pub(crate) fn post_handler_runnable_at_front(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.vm_post_handler_runnable(handler_key, runnable, 0, true);

        Some(())
    }

    pub(crate) fn post_delayed_handler_runnable(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };
        let DexValue::Long(delay_millis) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
            return None;
        };

        if high_slot_value != delay_millis {
            return None;
        }

        self.vm_post_handler_runnable(handler_key, runnable, delay_millis, false);

        Some(())
    }

    // cite: frameworks-base Handler.java#removeCallbacks
    // cite: frameworks-base MessageQueue.java#removeMessages
    pub(crate) fn remove_handler_callbacks(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let handler_key = map_identity_key(&invocation.arguments[0]);
        let runnable = match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[1].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        self.remove_handler_runnables(&handler_key, Some(&runnable));

        Some(())
    }

    pub(crate) fn post_choreographer_frame_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2
            || !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.store_choreographer_frame_callback(invocation.arguments[1].clone(), 0)
    }

    pub(crate) fn post_delayed_choreographer_frame_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 4 {
            return None;
        }

        let DexValue::Long(delay_millis) = invocation.arguments[2] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
            return None;
        };
        if delay_millis != high_slot_value {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.store_choreographer_frame_callback(invocation.arguments[1].clone(), delay_millis)
    }

    pub(crate) fn remove_choreographer_frame_callback(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2
            || !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.vm_remove_choreographer_frame_callback(&invocation.arguments[1]);

        Some(())
    }

    pub(crate) fn post_choreographer_callback(
        &self,
        invocation: &DexInvocation,
        delayed: bool,
    ) -> Option<()> {
        let expected_len = if delayed { 6 } else { 4 };
        if invocation.arguments.len() != expected_len
            || !dex_value_is_object_like(&invocation.arguments[0])
        {
            return None;
        }
        let DexValue::Int(callback_type) = invocation.arguments[1] else {
            return None;
        };
        if !(0..=4).contains(&callback_type) || !dex_value_is_object_like(&invocation.arguments[2])
        {
            return None;
        }
        let delay_millis = if delayed {
            let DexValue::Long(delay_millis) = invocation.arguments[4] else {
                return None;
            };
            let DexValue::Long(high_slot_value) = invocation.arguments[5] else {
                return None;
            };
            if delay_millis != high_slot_value {
                return None;
            }
            delay_millis
        } else {
            0
        };

        // cite: frameworks-base Choreographer.java#postCallback, postCallbackDelayedInternal
        self.post_choreographer_runnable_callback(
            callback_type,
            invocation.arguments[2].clone(),
            invocation.arguments[3].clone(),
            delay_millis,
        );

        Some(())
    }

    pub(crate) fn remove_choreographer_callbacks(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 4 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(callback_type) = invocation.arguments[1] else {
            return None;
        };
        if !(0..=4).contains(&callback_type) {
            return None;
        }

        // cite: frameworks-base Choreographer.java#removeCallbacks, removeCallbacksInternal
        self.remove_choreographer_runnable_callbacks(
            callback_type,
            &invocation.arguments[2],
            &invocation.arguments[3],
        );

        Some(())
    }

    fn store_choreographer_frame_callback(
        &self,
        callback: DexValue,
        delay_millis: i64,
    ) -> Option<()> {
        // cite: frameworks-base Choreographer.java#postFrameCallbackDelayed, postCallbackDelayedInternal
        self.vm_post_choreographer_frame_callback(callback, delay_millis);

        Some(())
    }

    pub(crate) fn handler_obtain_message(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(what) = invocation.arguments[1] else {
            return None;
        };
        let object = match &invocation.arguments[2] {
            DexValue::Null | DexValue::Int(0) => DexValue::Null,
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[2].clone(),
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        let message = message_pool::obtain(self);
        self.write_stored_instance_field(&message, &message_int_field("what"), DexValue::Int(what));
        self.write_stored_instance_field(&message, &message_object_field("obj"), object);
        self.write_stored_instance_field(
            &message,
            &message_handler_field("target"),
            invocation.arguments[0].clone(),
        );

        Some(message)
    }
}

pub(crate) fn message_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn message_object_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn message_handler_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/os/Message;".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
        name: name.to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn lock_support_unpark(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Null | DexValue::Int(0) => Some(()),
            value if dex_value_is_object_like(value) => {
                self.unpark_thread(value)?;
                Some(())
            }
            _ => None,
        }
    }
}
