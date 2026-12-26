use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::{FrameworkClassSpec, ACC_PUBLIC};

// cite: frameworks-base AndroidException.java#AndroidException
// cite: frameworks-base AndroidRuntimeException.java#AndroidRuntimeException
// cite: frameworks-base BadParcelableException.java#BadParcelableException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    exception("Landroid/util/AndroidException;", "Ljava/lang/Exception;"),
    exception(
        "Landroid/util/AndroidRuntimeException;",
        "Ljava/lang/RuntimeException;",
    ),
    exception(
        "Landroid/os/BadParcelableException;",
        "Landroid/util/AndroidRuntimeException;",
    ),
];

const fn exception(descriptor: &'static str, superclass: &'static str) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    }
}
