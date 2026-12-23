use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    pub(crate) fn current_guest_thread(&self) -> DexValue {
        self.vm_current_guest_thread()
    }
}

impl dyn FrameworkVm + '_ {
    // cite: libcore Thread.java#Thread, init2
    pub(crate) fn initialize_thread(
        &self,
        invocation: &DexInvocation,
        parameters: &[String],
    ) -> Option<()> {
        let thread = &invocation.arguments[0];
        let parent = self.current_guest_thread();
        for field in [
            thread_daemon_field(),
            thread_field("priority", "I"),
            thread_context_class_loader_field(),
            thread_field("group", THREAD_GROUP),
        ] {
            if let Some(value) = self.read_stored_instance_field(&parent, &field) {
                self.write_stored_instance_field(thread, &field, value);
            }
        }
        let mut index = 1;
        for parameter in parameters {
            let argument = invocation.arguments.get(index)?;
            match parameter.as_str() {
                "Ljava/lang/Runnable;" => {
                    self.write_stored_instance_field(
                        thread,
                        &thread_target_field(),
                        argument.clone(),
                    );
                }
                "Ljava/lang/String;" => self.thread_store_name_from_argument(invocation, index)?,
                THREAD_GROUP if dex_value_is_object_like(argument) => {
                    self.write_stored_instance_field(
                        thread,
                        &thread_field("group", THREAD_GROUP),
                        argument.clone(),
                    );
                }
                _ => {}
            }
            index += if parameter == "J" { 2 } else { 1 };
        }
        Some(())
    }

    // cite: libcore Thread.java#exit, join
    pub(crate) fn mark_thread_terminated(&self, thread: &DexValue) {
        self.write_stored_instance_field(
            thread,
            &thread_field("terminated", "Z"),
            DexValue::Int(1),
        );
        let joiners = self
            .framework()
            .collections
            .borrow_mut()
            .condition_waiters
            .remove(&thread_join_key(thread));
        for joiner in joiners.into_iter().flatten() {
            self.unpark_thread(&joiner);
        }
    }

    pub(crate) fn thread_start(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &thread_started_field(),
            DexValue::Int(1),
        )
        .then_some(())
    }

    pub(crate) fn thread_target(&self, thread: &DexValue) -> Option<DexValue> {
        if !dex_value_is_object_like(thread) {
            return None;
        }

        self.read_stored_instance_field(thread, &thread_target_field())
    }

    pub(crate) fn thread_set_daemon(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };
        let daemon = if value == 0 { 0 } else { 1 };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &thread_daemon_field(),
            DexValue::Int(daemon),
        )
        .then_some(())
    }

    pub(crate) fn thread_set_context_class_loader(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        match &invocation.arguments[1] {
            DexValue::Null => {}
            value if dex_value_is_object_like(value) => {}
            _ => return None,
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &thread_context_class_loader_field(),
            invocation.arguments[1].clone(),
        )
        .then_some(())
    }

    pub(crate) fn thread_set_name(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.thread_store_name(invocation)
    }

    // cite: libcore Thread.java#getName
    pub(crate) fn thread_get_name(&self, invocation: &DexInvocation) -> Option<String> {
        let receiver = invocation.arguments.first()?;
        if let Some(DexValue::String(name)) =
            self.read_stored_instance_field(receiver, &thread_name_field())
        {
            return Some(name.as_ref().to_owned());
        }
        match receiver {
            DexValue::Reference(reference) if reference.ends_with(":main") => {
                Some("main".to_owned())
            }
            DexValue::Object(obj) => Some(format!("Thread-{}", obj.id)),
            DexValue::Reference(_) => Some("main".to_owned()),
            _ => None,
        }
    }

    fn thread_store_name(&self, invocation: &DexInvocation) -> Option<()> {
        self.thread_store_name_from_argument(invocation, 1)
    }

    fn thread_store_name_from_argument(
        &self,
        invocation: &DexInvocation,
        index: usize,
    ) -> Option<()> {
        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let name = invocation.arguments.get(index)?;

        match name {
            DexValue::String(_) => {}
            _ => return None,
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &thread_name_field(),
            name.clone(),
        )
        .then_some(())
    }

    pub(crate) fn initialize_throwable_message(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let message = self.throwable_message_argument(&invocation.arguments[1])?;

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &throwable_detail_message_field(),
            message,
        )
        .then_some(())
    }

    pub(crate) fn initialize_throwable_message_and_cause(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let message = self.throwable_message_argument(&invocation.arguments[1])?;
        match &invocation.arguments[2] {
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::Null | DexValue::Int(0) => {}
            _ => return None,
        }

        let cause = match &invocation.arguments[2] {
            DexValue::Int(0) => DexValue::Null,
            value => value.clone(),
        };

        if !self.write_stored_instance_field(
            &invocation.arguments[0],
            &throwable_detail_message_field(),
            message,
        ) {
            return None;
        }

        self.write_stored_instance_field(&invocation.arguments[0], &throwable_cause_field(), cause)
            .then_some(())
    }

    pub(crate) fn initialize_throwable_cause(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::Null | DexValue::Int(0) => {}
            _ => return None,
        }

        let cause = match &invocation.arguments[1] {
            DexValue::Int(0) => DexValue::Null,
            value => value.clone(),
        };

        self.write_stored_instance_field(&invocation.arguments[0], &throwable_cause_field(), cause)
            .then_some(())
    }

    fn throwable_message_argument(&self, value: &DexValue) -> Option<DexValue> {
        match value {
            DexValue::String(_) => Some(value.clone()),
            DexValue::Null | DexValue::Int(0) => Some(DexValue::Null),
            DexValue::Object(_) | DexValue::Reference(_)
                if self.value_matches_type(value, "Ljava/lang/String;") =>
            {
                Some(value.clone())
            }
            DexValue::Object(_)
            | DexValue::Reference(_)
            | DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_) => None,
        }
    }

    pub(crate) fn throwable_print_stack_trace(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        // cite: libcore Throwable.java#printStackTrace, toString
        let mut current = invocation.arguments[0].clone();
        let mut printed = 0;
        while dex_value_is_object_like(&current) {
            let class_descriptor = match &current {
                DexValue::Object(object) => object.class_descriptor.clone(),
                DexValue::Reference(reference) => {
                    std::rc::Rc::from(reference_descriptor(reference)?.to_owned())
                }
                _ => return None,
            };
            let class_name = descriptor_to_java_name(&class_descriptor)?;
            let header = match self
                .read_stored_instance_field(&current, &throwable_detail_message_field())
            {
                Some(DexValue::String(message)) => format!("{class_name}: {message}"),
                _ => class_name,
            };
            if printed == 0 {
                eprintln!("{header}");
            } else {
                eprintln!("Caused by: {header}");
            }

            printed += 1;
            if printed > 8 {
                break;
            }
            current = self
                .read_stored_instance_field(&current, &throwable_cause_field())
                .unwrap_or(DexValue::Null);
        }

        Some(())
    }

    pub(crate) fn throwable_init_cause(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) | DexValue::Null | DexValue::Int(0) => {}
            _ => return None,
        }

        let cause = match &invocation.arguments[1] {
            DexValue::Int(0) => DexValue::Null,
            value => value.clone(),
        };
        let throwable = invocation.arguments[0].clone();

        self.write_stored_instance_field(&throwable, &throwable_cause_field(), cause)
            .then_some(throwable)
    }

    pub(crate) fn throwable_add_suppressed(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[1]) {
            return None;
        }

        let mut suppressed = match self
            .read_stored_instance_field(&invocation.arguments[0], &throwable_suppressed_field())
        {
            Some(array) => self.array_to_vec(&array).unwrap_or_default(),
            None => Vec::new(),
        };
        suppressed.push(invocation.arguments[1].clone());

        let array = self.allocate_filled_array("[Ljava/lang/Throwable;".to_owned(), suppressed);

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &throwable_suppressed_field(),
            array,
        )
        .then_some(())
    }

    pub(crate) fn throwable_get_suppressed(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let suppressed = match self
            .read_stored_instance_field(&invocation.arguments[0], &throwable_suppressed_field())
        {
            Some(array) => self.array_to_vec(&array).unwrap_or_default(),
            None => Vec::new(),
        };

        Some(self.allocate_filled_array("[Ljava/lang/Throwable;".to_owned(), suppressed))
    }
}

pub(crate) fn throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}

pub(crate) fn throwable_cause_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "cause".to_owned(),
    }
}

fn throwable_suppressed_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "[Ljava/lang/Throwable;".to_owned(),
        name: "suppressedExceptions".to_owned(),
    }
}

pub(crate) fn object_notify_all(invocation: &DexInvocation) -> Option<()> {
    if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
        return None;
    }

    Some(())
}

pub(crate) fn thread_reference(invocation: &DexInvocation) -> Option<()> {
    (invocation.arguments.len() == 1 && dex_value_is_object_like(&invocation.arguments[0]))
        .then_some(())
}

pub(crate) fn thread_uncaught_exception_handler() -> DexValue {
    DexValue::Reference(std::rc::Rc::from(
        "Ljava/lang/Thread$UncaughtExceptionHandler;:bootstrap",
    ))
}

pub(crate) fn thread_uncaught_exception(invocation: &DexInvocation) -> Option<()> {
    if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
        return None;
    }
    if !dex_value_is_object_like(&invocation.arguments[1])
        || !dex_value_is_object_like(&invocation.arguments[2])
    {
        return None;
    }

    Some(())
}

pub(crate) const THREAD_GROUP: &str = "Ljava/lang/ThreadGroup;";

pub(crate) fn thread_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn thread_join_key(thread: &DexValue) -> String {
    format!("join:{}", map_identity_key(thread))
}

fn thread_daemon_field() -> DexFieldId {
    thread_field("daemon", "Z")
}

fn thread_started_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "started".to_owned(),
    }
}

fn thread_target_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/Runnable;".to_owned(),
        name: "target".to_owned(),
    }
}

fn thread_context_class_loader_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/ClassLoader;".to_owned(),
        name: "contextClassLoader".to_owned(),
    }
}

fn thread_name_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Thread;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "name".to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn initialize_integer_box(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(value) = invocation.arguments[1] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &integer_value_field(),
            DexValue::Int(value),
        )
        .then_some(())
    }

    pub(crate) fn integer_int_value(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Reference(reference) => {
                reference.strip_prefix("Ljava/lang/Integer;:")?.parse().ok()
            }
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &integer_value_field())? {
                    DexValue::Int(value) => Some(value),
                    _ => None,
                }
            }
            // cite: libcore Integer.java#intValue
            DexValue::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn initialize_float_box(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let value = float_box_argument(&invocation.arguments[1])?;

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &float_value_field(),
            DexValue::Float(value),
        )
        .then_some(())
    }

    pub(crate) fn float_float_value(&self, invocation: &DexInvocation) -> Option<f32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Reference(reference) => boxed_float_reference_value(reference),
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &float_value_field())? {
                    DexValue::Float(value) => Some(value),
                    DexValue::Int(bits) => Some(f32::from_bits(bits as u32)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn initialize_long_box(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Long(value) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[2] else {
            return None;
        };
        if high_slot_value != value {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &long_value_field(),
            DexValue::Long(value),
        )
        .then_some(())
    }

    pub(crate) fn initialize_double_box(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Long(value) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Long(high_slot_value) = invocation.arguments[2] else {
            return None;
        };
        if high_slot_value != value {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &double_value_field(),
            DexValue::Long(value),
        )
        .then_some(())
    }

    pub(crate) fn double_double_value(&self, invocation: &DexInvocation) -> Option<i64> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Reference(reference) => boxed_double_reference_value(reference),
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &double_value_field())? {
                    DexValue::Long(value) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn long_long_value(&self, invocation: &DexInvocation) -> Option<i64> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Reference(reference) => boxed_long_reference_value(reference),
            value if dex_value_is_object_like(value) => {
                match self.read_stored_instance_field(value, &long_value_field())? {
                    DexValue::Long(value) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

fn integer_value_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Integer;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "value".to_owned(),
    }
}

fn float_box_argument(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(value) => Some(*value),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Long(_)
        | DexValue::String(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => None,
    }
}

fn float_value_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Float;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: "value".to_owned(),
    }
}

fn long_value_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Long;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: "value".to_owned(),
    }
}

fn double_value_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Double;".to_owned(),
        type_descriptor: "D".to_owned(),
        name: "value".to_owned(),
    }
}

// cite: libcore Integer.java#toString
pub(crate) fn int_to_string_radix(value: i64, radix: u32) -> String {
    if value == 0 {
        return "0".to_owned();
    }

    let negative = value < 0;
    let mut magnitude = value.unsigned_abs();
    let mut digits = Vec::new();
    while magnitude > 0 {
        let digit = (magnitude % u64::from(radix)) as u32;
        digits.push(std::char::from_digit(digit, radix).expect("digit within radix"));
        magnitude /= u64::from(radix);
    }
    if negative {
        digits.push('-');
    }

    digits.iter().rev().collect()
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn enum_value_of(&self, invocation: &DexInvocation) -> Option<DexExecutionResult> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let class_descriptor = class_reference_descriptor_from_value(&invocation.arguments[0])?;
        let DexValue::String(name) = &invocation.arguments[1] else {
            return None;
        };
        let field = DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: class_descriptor.to_owned(),
            name: name.clone().to_string(),
        };

        if let Some(value) = self
            .read_stored_static_field(&field)
            .or_else(|| self.bootstrap_static_field(&field))
            .or_else(|| self.enum_value_by_name(class_descriptor, name))
        {
            return Some(DexExecutionResult::Value(value));
        }

        Some(DexExecutionResult::Throw(
            self.illegal_argument_exception_for_missing_enum(class_descriptor, name),
        ))
    }

    fn illegal_argument_exception_for_missing_enum(
        &self,
        class_descriptor: &str,
        name: &str,
    ) -> DexValue {
        let exception = self.allocate_object("Ljava/lang/IllegalArgumentException;".to_owned());
        self.write_stored_instance_field(
            &exception,
            &enum_throwable_detail_message_field(),
            DexValue::String(std::rc::Rc::from(format!(
                "No enum constant {class_descriptor}.{name}"
            ))),
        );

        exception
    }
}

fn enum_throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}
