use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

const EGL_RED_SIZE: i32 = 12324;
const EGL_GREEN_SIZE: i32 = 12323;
const EGL_BLUE_SIZE: i32 = 12322;
const EGL_ALPHA_SIZE: i32 = 12321;
const EGL_DEPTH_SIZE: i32 = 12325;
const EGL_STENCIL_SIZE: i32 = 12326;
const EGL_BUFFER_SIZE: i32 = 12320;
const EGL_CONFIG_CAVEAT: i32 = 12327;
const EGL_CONFIG_ID: i32 = 12328;
const EGL_LEVEL: i32 = 0x3029;
const EGL_MAX_PBUFFER_HEIGHT: i32 = 0x302A;
const EGL_MAX_PBUFFER_PIXELS: i32 = 0x302B;
const EGL_MAX_PBUFFER_WIDTH: i32 = 0x302C;
const EGL_NATIVE_RENDERABLE: i32 = 0x302D;
const EGL_NATIVE_VISUAL_ID: i32 = 0x302E;
const EGL_NATIVE_VISUAL_TYPE: i32 = 0x302F;
const EGL_TRANSPARENT_TYPE: i32 = 0x3034;
const EGL_TRANSPARENT_BLUE_VALUE: i32 = 0x3035;
const EGL_TRANSPARENT_GREEN_VALUE: i32 = 0x3036;
const EGL_TRANSPARENT_RED_VALUE: i32 = 0x3037;
const EGL_BIND_TO_TEXTURE_RGB: i32 = 0x3039;
const EGL_BIND_TO_TEXTURE_RGBA: i32 = 0x303A;
const EGL_MIN_SWAP_INTERVAL: i32 = 0x303B;
const EGL_MAX_SWAP_INTERVAL: i32 = 0x303C;
const EGL_LUMINANCE_SIZE: i32 = 0x303D;
const EGL_ALPHA_MASK_SIZE: i32 = 0x303E;
const EGL_COLOR_BUFFER_TYPE: i32 = 0x303F;
const EGL_CONFORMANT: i32 = 0x3042;
const EGL_RGB_BUFFER: i32 = 0x308E;
const EGL_SAMPLES: i32 = 12337;
const EGL_SAMPLE_BUFFERS: i32 = 12338;
const EGL_SURFACE_TYPE: i32 = 12339;
const EGL_NONE: i32 = 12344;
const EGL_RENDERABLE_TYPE: i32 = 12352;
const EGL_COVERAGE_BUFFERS_NV: i32 = 12512;
const EGL_COVERAGE_SAMPLES_NV: i32 = 12513;

// cite: frameworks-base com_google_android_gles_jni_EGLImpl.cpp#eglChooseConfig, eglGetConfigAttrib, eglGetDisplay, eglInitialize, eglGetError
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljavax/microedition/khronos/egl/EGL;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/microedition/khronos/egl/EGL10;",
        superclass: None,
        interfaces: &["Ljavax/microedition/khronos/egl/EGL;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "EGL_SUCCESS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(12288),
            },
            StaticFieldSpec {
                name: "EGL_BUFFER_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_BUFFER_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_ALPHA_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_ALPHA_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_BLUE_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_BLUE_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_GREEN_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_GREEN_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_RED_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_RED_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_DEPTH_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_DEPTH_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_STENCIL_SIZE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_STENCIL_SIZE),
            },
            StaticFieldSpec {
                name: "EGL_SAMPLES",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_SAMPLES),
            },
            StaticFieldSpec {
                name: "EGL_SAMPLE_BUFFERS",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_SAMPLE_BUFFERS),
            },
            StaticFieldSpec {
                name: "EGL_NONE",
                type_descriptor: "I",
                value: StaticFieldValue::Int(EGL_NONE),
            },
            StaticFieldSpec {
                name: "EGL_DEFAULT_DISPLAY",
                type_descriptor: "Ljava/lang/Object;",
                value: StaticFieldValue::Dynamic(egl_default_display),
            },
            StaticFieldSpec {
                name: "EGL_NO_DISPLAY",
                type_descriptor: "Ljavax/microedition/khronos/egl/EGLDisplay;",
                value: StaticFieldValue::Dynamic(egl_no_display),
            },
            StaticFieldSpec {
                name: "EGL_NO_CONTEXT",
                type_descriptor: "Ljavax/microedition/khronos/egl/EGLContext;",
                value: StaticFieldValue::Dynamic(egl_no_context),
            },
            StaticFieldSpec {
                name: "EGL_NO_SURFACE",
                type_descriptor: "Ljavax/microedition/khronos/egl/EGLSurface;",
                value: StaticFieldValue::Dynamic(egl_no_surface),
            },
        ],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "eglChooseConfig",
                proto: "(Ljavax/microedition/khronos/egl/EGLDisplay;[I[Ljavax/microedition/khronos/egl/EGLConfig;I[I)Z",
                handler: egl_choose_config,
            },
            MethodSpec {
                name: "eglGetConfigAttrib",
                proto: "(Ljavax/microedition/khronos/egl/EGLDisplay;Ljavax/microedition/khronos/egl/EGLConfig;I[I)Z",
                handler: egl_get_config_attrib,
            },
            MethodSpec {
                name: "eglGetDisplay",
                proto: "(Ljava/lang/Object;)Ljavax/microedition/khronos/egl/EGLDisplay;",
                handler: egl_get_display,
            },
            MethodSpec {
                name: "eglInitialize",
                proto: "(Ljavax/microedition/khronos/egl/EGLDisplay;[I)Z",
                handler: egl_initialize,
            },
            MethodSpec {
                name: "eglGetError",
                proto: "()I",
                handler: egl_get_error,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/microedition/khronos/egl/EGLConfig;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/microedition/khronos/egl/EGLDisplay;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/microedition/khronos/egl/EGLContext;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getEGL",
            proto: "()Ljavax/microedition/khronos/egl/EGL;",
            handler: egl_context_get_egl,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljavax/microedition/khronos/egl/EGLSurface;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn egl_default_display(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljavax/microedition/khronos/egl/EGLDisplay;:default",
    )))
}

fn egl_no_display(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljavax/microedition/khronos/egl/EGLDisplay;:none",
    )))
}

fn egl_no_context(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljavax/microedition/khronos/egl/EGLContext;:none",
    )))
}

fn egl_no_surface(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(Rc::from(
        "Ljavax/microedition/khronos/egl/EGLSurface;:none",
    )))
}

fn egl_context_get_egl(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljavax/microedition/khronos/egl/EGL10;:default"),
    ))))
}

fn egl_get_display(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from("Ljavax/microedition/khronos/egl/EGLDisplay;:default"),
    ))))
}

fn egl_initialize(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(version_arr) = call.arg(2) {
        if let Some(len) = call.vm().array_len(version_arr) {
            if len >= 2 {
                call.vm().array_set(version_arr, 0, DexValue::Int(1));
                call.vm().array_set(version_arr, 1, DexValue::Int(4));
            }
        }
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

fn egl_get_error(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(12288)))
}

// cite: frameworks-base GLHelper.java#EGL_CONFIG_CAVEAT
// cite: frameworks-base PixelFormat.java#RGBA_8888
fn default_config_attrib(attr: i32) -> Option<i32> {
    match attr {
        EGL_CONFIG_CAVEAT | EGL_NATIVE_VISUAL_TYPE | EGL_TRANSPARENT_TYPE => Some(EGL_NONE),
        EGL_LEVEL
        | EGL_MAX_PBUFFER_HEIGHT
        | EGL_MAX_PBUFFER_PIXELS
        | EGL_MAX_PBUFFER_WIDTH
        | EGL_NATIVE_RENDERABLE
        | EGL_TRANSPARENT_BLUE_VALUE
        | EGL_TRANSPARENT_GREEN_VALUE
        | EGL_TRANSPARENT_RED_VALUE
        | EGL_BIND_TO_TEXTURE_RGB
        | EGL_BIND_TO_TEXTURE_RGBA
        | EGL_LUMINANCE_SIZE
        | EGL_ALPHA_MASK_SIZE => Some(0),
        EGL_NATIVE_VISUAL_ID | EGL_MIN_SWAP_INTERVAL | EGL_MAX_SWAP_INTERVAL => Some(1),
        EGL_COLOR_BUFFER_TYPE => Some(EGL_RGB_BUFFER),
        EGL_CONFORMANT => Some(4),
        EGL_RED_SIZE => Some(8),
        EGL_GREEN_SIZE => Some(8),
        EGL_BLUE_SIZE => Some(8),
        EGL_ALPHA_SIZE => Some(8),
        EGL_BUFFER_SIZE => Some(32),
        EGL_DEPTH_SIZE => Some(16),
        EGL_STENCIL_SIZE => Some(0),
        EGL_SAMPLES => Some(0),
        EGL_SAMPLE_BUFFERS => Some(0),
        EGL_SURFACE_TYPE => Some(4),
        EGL_RENDERABLE_TYPE => Some(4),
        EGL_CONFIG_ID => Some(1),
        _ => None,
    }
}

pub(crate) fn attrib_list_matches_default(
    call: &FrameworkCall<'_>,
    attrib_list: &DexValue,
    offset: usize,
) -> bool {
    let Some(len) = call.vm().array_len(attrib_list) else {
        return true;
    };
    let mut i = offset;
    while i < len {
        let attr = match call.vm().array_get(attrib_list, i) {
            Some(DexValue::Int(v)) => v,
            _ => break,
        };
        if attr == EGL_NONE {
            break;
        }
        let req_val = match call.vm().array_get(attrib_list, i + 1) {
            Some(DexValue::Int(v)) => v,
            _ => break,
        };
        i += 2;
        if attr == EGL_COVERAGE_BUFFERS_NV || attr == EGL_COVERAGE_SAMPLES_NV {
            if req_val > 0 {
                return false;
            }
            continue;
        }
        if let Some(actual) = default_config_attrib(attr) {
            if attr == EGL_RENDERABLE_TYPE || attr == EGL_CONFORMANT {
                if (actual & req_val) != req_val {
                    return false;
                }
            } else if actual < req_val {
                return false;
            }
        }
    }
    true
}

// cite: frameworks-base com_google_android_gles_jni_EGLImpl.cpp#eglChooseConfig
fn egl_choose_config(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_egl, _display, attrib_list, configs, DexValue::Int(config_size), num_config]) =
        call.args()
    else {
        return Ok(None);
    };
    let matched = attrib_list_matches_default(call, attrib_list, 0);
    let count = i32::from(matched);
    if !matches!(num_config, DexValue::Null) && call.vm().array_len(num_config).unwrap_or(0) >= 1 {
        call.vm().array_set(num_config, 0, DexValue::Int(count));
    }
    if matched && !matches!(configs, DexValue::Null) && *config_size >= 1 {
        let cfg = DexValue::Reference(Rc::from(
            "Ljavax/microedition/khronos/egl/EGLConfig;:rgba8888",
        ));
        if call.vm().array_len(configs).unwrap_or(0) >= 1 {
            call.vm().array_set(configs, 0, cfg);
        }
    }
    Ok(Some(DexExecutionResult::Int(1)))
}

// cite: frameworks-base com_google_android_gles_jni_EGLImpl.cpp#eglGetConfigAttrib
fn egl_get_config_attrib(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_egl, _display, _config, DexValue::Int(attribute), value_out]) = call.args() else {
        return Ok(None);
    };
    let Some(val) = default_config_attrib(*attribute) else {
        return Ok(Some(DexExecutionResult::Int(0)));
    };
    if !matches!(value_out, DexValue::Null) && call.vm().array_len(value_out).unwrap_or(0) >= 1 {
        call.vm().array_set(value_out, 0, DexValue::Int(val));
    }
    Ok(Some(DexExecutionResult::Int(1)))
}
