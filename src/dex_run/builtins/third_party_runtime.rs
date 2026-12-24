use super::super::*;

impl DexProgram {
    pub(super) fn invoke_third_party_runtime_builtin(
        &self,
        method: &DexMethodId,
        invocation: Option<&DexInvocation>,
    ) -> Option<DexExecutionResult> {
        if method.matches_builtin_signature(
            "Lcom/google/firebase/analytics/FirebaseAnalytics;",
            "getInstance",
            "(Landroid/content/Context;)Lcom/google/firebase/analytics/FirebaseAnalytics;",
        ) {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Lcom/google/firebase/analytics/FirebaseAnalytics;.bootstrap"),
            )));
        }

        if method.matches_builtin_signature(
            "Lcom/google/android/gms/internal/measurement/w6;",
            "<init>",
            "(Lcom/google/android/gms/internal/measurement/j7;Ljava/lang/Boolean;)V",
        ) {
            return Some(DexExecutionResult::Void);
        }

        if method.matches_builtin_signature(
            "Lcom/google/android/gms/internal/measurement/j7;",
            "a",
            "(Lcom/google/android/gms/internal/measurement/f7;)V",
        ) {
            return Some(DexExecutionResult::Void);
        }

        if method.matches_builtin_signature("Lw8/b0;", "getCoroutineContext", "()La8/i;") {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("La8/i;.bootstrap"),
            )));
        }

        if method.matches_builtin_signature("Lw8/d0;", "z", "(Lw8/b0;La8/i;Lw8/c0;Lk8/e;I)Lw8/v1;")
        {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Lw8/v1;.bootstrap"),
            )));
        }

        if method.matches_builtin_signature("Lw8/d0;", "y", "(Lw8/b0;La8/i;Lw8/c0;Lk8/e;)Lw8/v1;") {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Lw8/v1;.bootstrap"),
            )));
        }

        if method.matches_builtin_signature(
            "Lm2/b;",
            "f",
            "(Landroid/content/pm/PackageManager;Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
        ) {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Landroid/content/pm/PackageInfo;.bootstrap"),
            )));
        }

        if method.matches_builtin_signature(
            "Ln/n0;",
            "setWindowCallback",
            "(Landroid/view/Window$Callback;)V",
        ) {
            return Some(DexExecutionResult::Void);
        }

        if method.matches_builtin_signature(
            "Ln/n0;",
            "setWindowTitle",
            "(Ljava/lang/CharSequence;)V",
        ) {
            return Some(DexExecutionResult::Void);
        }

        if method.matches_builtin_signature(
            "Landroidx/lifecycle/k;",
            "a",
            "()Landroidx/lifecycle/l;",
        ) {
            let invocation = invocation?;
            return legacy_r8_fields::lifecycle_event_target_state(&invocation.arguments)
                .map(DexExecutionResult::Value);
        }

        if method.matches_builtin_signature("Ld0/g;", "<init>", "(Lg/F;)V") {
            let invocation = invocation?;
            self.store_constructor_argument_in_field(
                invocation,
                "Ld0/g;",
                "a",
                "Ljava/lang/Object;",
            )?;
            return Some(DexExecutionResult::Void);
        }

        if method.matches_builtin_signature("Lt2/g;", "c", "()Lt2/g;") {
            return Some(DexExecutionResult::Value(DexValue::Reference(
                std::rc::Rc::from("Lt2/g;.default"),
            )));
        }

        if method.matches_builtin_signature("Lt2/g;", "b", "(Ljava/lang/Class;)Ljava/lang/Object;")
        {
            let invocation = invocation?;
            if invocation.arguments.get(1)
                == Some(&DexValue::Reference(std::rc::Rc::from(
                    "Ljava/lang/Class;:La3/e;",
                )))
            {
                return Some(DexExecutionResult::Value(DexValue::Reference(
                    std::rc::Rc::from("La3/e;.bootstrap"),
                )));
            }
        }

        if matches!(method.class_descriptor.as_str(), "Lo8/a;" | "LB1/a;")
            && method.name == "a"
            && method.proto.descriptor_is("()Ljava/util/Random;")
        {
            return self
                .fw()
                .new_java_object("Ljava/util/Random;", &[], &[], 0)
                .ok()
                .map(DexExecutionResult::Value);
        }

        None
    }
}
