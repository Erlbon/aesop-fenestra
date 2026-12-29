use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::javax::microedition::khronos::egl::attrib_list_matches_default;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_PUBLIC,
};

const HANDLE: &str = "Landroid/opengl/EGLObjectHandle;";
const DISPLAY: &str = "Landroid/opengl/EGLDisplay;";
const CONFIG: &str = "Landroid/opengl/EGLConfig;";
const CONTEXT: &str = "Landroid/opengl/EGLContext;";
const SURFACE: &str = "Landroid/opengl/EGLSurface;";
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;

const fn handle_class(descriptor: &'static str, superclass: &'static str) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    }
}

macro_rules! method {
    ($name:literal, $proto:literal, $handler:expr) => {
        MethodSpec {
            name: $name,
            proto: $proto,
            handler: $handler,
        }
    };
}

// cite: frameworks-base android_opengl_EGL14.cpp#eglGetDisplay, eglInitialize, eglChooseConfig, eglCreateContext, eglCreatePbufferSurface, eglMakeCurrent, eglDestroySurface, eglDestroyContext, eglReleaseThread, eglTerminate
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    handle_class(HANDLE, "Ljava/lang/Object;"),
    handle_class(DISPLAY, HANDLE),
    handle_class(CONFIG, HANDLE),
    handle_class(CONTEXT, HANDLE),
    handle_class(SURFACE, HANDLE),
    FrameworkClassSpec {
        descriptor: "Landroid/opengl/EGL14;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        // cite: frameworks-base android_opengl_EGL14.cpp#EGL_NO_DISPLAY, EGL_NO_CONTEXT, EGL_NO_SURFACE
        static_fields: &[
            StaticFieldSpec {
                name: "EGL_NO_DISPLAY",
                type_descriptor: DISPLAY,
                value: StaticFieldValue::Dynamic(no_display),
            },
            StaticFieldSpec {
                name: "EGL_NO_CONTEXT",
                type_descriptor: CONTEXT,
                value: StaticFieldValue::Dynamic(no_context),
            },
            StaticFieldSpec {
                name: "EGL_NO_SURFACE",
                type_descriptor: SURFACE,
                value: StaticFieldValue::Dynamic(no_surface),
            },
        ],
        instance_fields: &[],
        methods: &[
            method!(
                "eglGetDisplay",
                "(I)Landroid/opengl/EGLDisplay;",
                get_display
            ),
            method!(
                "eglInitialize",
                "(Landroid/opengl/EGLDisplay;[II[II)Z",
                initialize
            ),
            method!(
                "eglChooseConfig",
                "(Landroid/opengl/EGLDisplay;[II[Landroid/opengl/EGLConfig;II[II)Z",
                choose_config
            ),
            method!(
                "eglCreateContext",
                "(Landroid/opengl/EGLDisplay;Landroid/opengl/EGLConfig;Landroid/opengl/EGLContext;[II)Landroid/opengl/EGLContext;",
                create_context
            ),
            method!(
                "eglCreatePbufferSurface",
                "(Landroid/opengl/EGLDisplay;Landroid/opengl/EGLConfig;[II)Landroid/opengl/EGLSurface;",
                create_pbuffer_surface
            ),
            method!(
                "eglMakeCurrent",
                "(Landroid/opengl/EGLDisplay;Landroid/opengl/EGLSurface;Landroid/opengl/EGLSurface;Landroid/opengl/EGLContext;)Z",
                succeed
            ),
            method!(
                "eglDestroySurface",
                "(Landroid/opengl/EGLDisplay;Landroid/opengl/EGLSurface;)Z",
                succeed
            ),
            method!(
                "eglDestroyContext",
                "(Landroid/opengl/EGLDisplay;Landroid/opengl/EGLContext;)Z",
                succeed
            ),
            // cite: frameworks-base android_opengl_EGL14.cpp#eglGetCurrentDisplay, eglGetCurrentContext, eglQueryContext
            method!(
                "eglGetCurrentDisplay",
                "()Landroid/opengl/EGLDisplay;",
                current_display
            ),
            method!(
                "eglGetCurrentContext",
                "()Landroid/opengl/EGLContext;",
                current_context
            ),
            method!(
                "eglQueryContext",
                "(Landroid/opengl/EGLDisplay;Landroid/opengl/EGLContext;I[II)Z",
                query_context
            ),
            method!("eglReleaseThread", "()Z", succeed),
            method!("eglTerminate", "(Landroid/opengl/EGLDisplay;)Z", succeed),
        ],
    },
];

fn handle(class: &str, name: &str) -> DexValue {
    DexValue::Reference(format!("{class}:{name}").into())
}

fn no_display(_context: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(handle(DISPLAY, "none"))
}

fn no_context(_context: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(handle(CONTEXT, "none"))
}

fn no_surface(_context: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(handle(SURFACE, "none"))
}

fn succeed(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn get_display(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Int(display_id)) = call.arg(0) else {
        return Ok(None);
    };
    let name = if *display_id == 0 { "default" } else { "none" };
    Ok(Some(DexExecutionResult::Value(handle(DISPLAY, name))))
}

fn current_display(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(handle(DISPLAY, "default"))))
}

fn current_context(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(handle(CONTEXT, "current"))))
}

fn query_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, _, DexValue::Int(EGL_CONTEXT_CLIENT_VERSION), values, DexValue::Int(offset)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(offset) = index_in(call, values, *offset) else {
        return Ok(Some(illegal_argument(call)));
    };
    call.vm().array_set(values, offset, DexValue::Int(2));
    Ok(Some(DexExecutionResult::Int(1)))
}

fn initialize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, major, DexValue::Int(major_offset), minor, DexValue::Int(minor_offset)]) =
        call.args()
    else {
        return Ok(None);
    };
    for (array, offset, version) in [(major, major_offset, 1), (minor, minor_offset, 4)] {
        if matches!(array, DexValue::Null | DexValue::Int(0)) {
            continue;
        }
        let Some(offset) = index_in(call, array, *offset) else {
            return Ok(Some(illegal_argument(call)));
        };
        call.vm().array_set(array, offset, DexValue::Int(version));
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn choose_config(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [_, wanted, DexValue::Int(wanted_offset), configs, DexValue::Int(configs_offset), DexValue::Int(config_size), count, DexValue::Int(count_offset)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let (Some(wanted_offset), Some(count_offset)) = (
        index_in(call, wanted, *wanted_offset),
        index_in(call, count, *count_offset),
    ) else {
        return Ok(Some(illegal_argument(call)));
    };
    let matches = attrib_list_matches_default(call, wanted, wanted_offset);
    if matches && *config_size > 0 && !matches!(configs, DexValue::Null | DexValue::Int(0)) {
        let Some(offset) = index_in(call, configs, *configs_offset) else {
            return Ok(Some(illegal_argument(call)));
        };
        call.vm()
            .array_set(configs, offset, handle(CONFIG, "rgba8888"));
    }
    call.vm()
        .array_set(count, count_offset, DexValue::Int(i32::from(matches)));
    Ok(Some(DexExecutionResult::Int(1)))
}

fn index_in(call: &FrameworkCall<'_>, array: &DexValue, offset: i32) -> Option<usize> {
    let offset = usize::try_from(offset).ok()?;
    (offset < call.vm().array_len(array)?).then_some(offset)
}

fn illegal_argument(call: &FrameworkCall<'_>) -> DexExecutionResult {
    DexExecutionResult::Throw(call.alloc_object("Ljava/lang/IllegalArgumentException;"))
}

fn create_context(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(call.alloc_object(CONTEXT))))
}

fn create_pbuffer_surface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(call.alloc_object(SURFACE))))
}
