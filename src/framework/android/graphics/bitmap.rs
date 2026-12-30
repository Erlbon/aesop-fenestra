use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::app::impls::runtime_bitmap_unpainted_canvas_ops;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

// cite: frameworks-base Bitmap.java#Bitmap, Config, createBitmap, prepareToDraw, getWidth, getHeight, getConfig, getPixels, getPixel, setPixel, setPixels, recycle, isRecycled, hasAlpha, getByteCount, getRowBytes
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Bitmap;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "createBitmap",
                proto: "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
                handler: create_bitmap_simple,
            },
            MethodSpec {
                name: "createBitmap",
                proto: "(Landroid/util/DisplayMetrics;IILandroid/graphics/Bitmap$Config;ZLandroid/graphics/ColorSpace;)Landroid/graphics/Bitmap;",
                handler: create_bitmap,
            },
            // cite: frameworks-base Bitmap.java#createScaledBitmap, eraseColor
            MethodSpec {
                name: "createScaledBitmap",
                proto: "(Landroid/graphics/Bitmap;IIZ)Landroid/graphics/Bitmap;",
                handler: create_scaled_bitmap,
            },
            MethodSpec {
                name: "eraseColor",
                proto: "(I)V",
                handler: erase_color,
            },
            MethodSpec {
                name: "prepareToDraw",
                proto: "()V",
                handler: prepare_to_draw,
            },
            MethodSpec {
                name: "getWidth",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getHeight",
                proto: "()I",
                handler: get_dimension,
            },
            MethodSpec {
                name: "getConfig",
                proto: "()Landroid/graphics/Bitmap$Config;",
                handler: get_config,
            },
            // cite: frameworks-base Bitmap.java#getPixels, getPixel, setPixel, setPixels, recycle, isRecycled, hasAlpha, getByteCount, getRowBytes
            MethodSpec {
                name: "getPixels",
                proto: "([IIIIIII)V",
                handler: get_pixels,
            },
            MethodSpec {
                name: "getPixel",
                proto: "(II)I",
                handler: get_pixel,
            },
            MethodSpec {
                name: "setPixel",
                proto: "(III)V",
                handler: set_pixel,
            },
            MethodSpec {
                name: "setPixels",
                proto: "([IIIIIII)V",
                handler: set_pixels,
            },
            MethodSpec {
                name: "recycle",
                proto: "()V",
                handler: recycle_bitmap,
            },
            MethodSpec {
                name: "isRecycled",
                proto: "()Z",
                handler: is_recycled,
            },
            // cite: frameworks-base Bitmap.java#copyPixelsToBuffer
            MethodSpec {
                name: "copyPixelsToBuffer",
                proto: "(Ljava/nio/Buffer;)V",
                handler: copy_pixels_to_buffer,
            },
            // cite: frameworks-base Bitmap.java#isPremultiplied
            MethodSpec {
                name: "isPremultiplied",
                proto: "()Z",
                handler: is_premultiplied,
            },
            MethodSpec {
                name: "hasAlpha",
                proto: "()Z",
                handler: has_alpha,
            },
            MethodSpec {
                name: "getByteCount",
                proto: "()I",
                handler: get_byte_count,
            },
            // cite: frameworks-base Bitmap.java#getAllocationByteCount
            MethodSpec {
                name: "getAllocationByteCount",
                proto: "()I",
                handler: get_byte_count,
            },
            MethodSpec {
                name: "getRowBytes",
                proto: "()I",
                handler: get_row_bytes,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/graphics/Bitmap$Config;",
        superclass: Some("Ljava/lang/Enum;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[
            "ALPHA_8",
            "RGB_565",
            "ARGB_4444",
            "ARGB_8888",
            "RGBA_F16",
            "HARDWARE",
        ],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

// cite: frameworks-base Bitmap.java#createBitmap
fn create_bitmap_simple(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let [DexValue::Int(width), DexValue::Int(height), config] = args else {
        return Ok(None);
    };
    if *width <= 0 || *height <= 0 || !call.value_is_object_like(config) {
        return Ok(None);
    }

    let width = *width;
    let height = *height;
    let config = config.clone();
    let bitmap = call.alloc_object("Landroid/graphics/Bitmap;");
    for (field, value) in [
        (bitmap_int_field("width"), DexValue::Int(width)),
        (bitmap_int_field("height"), DexValue::Int(height)),
        (
            bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
            config,
        ),
        (bitmap_bool_field("mutable"), DexValue::Int(1)),
    ] {
        if !call.write_field(&bitmap, &field, value) {
            return Ok(None);
        }
    }

    Ok(Some(DexExecutionResult::Value(bitmap)))
}

fn create_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let [display_metrics, DexValue::Int(width), DexValue::Int(height), config, DexValue::Int(mutable), color_space] =
        args
    else {
        return Ok(None);
    };
    if *width <= 0 || *height <= 0 {
        return Ok(None);
    }
    let display_metrics_ok = matches!(display_metrics, DexValue::Null | DexValue::Int(0))
        || call.value_is_object_like(display_metrics);
    if !display_metrics_ok
        || !call.value_is_object_like(config)
        || !call.value_is_object_like(color_space)
    {
        return Ok(None);
    }

    let width = *width;
    let height = *height;
    let display_metrics = display_metrics.clone();
    let config = config.clone();
    let mutable = i32::from(*mutable != 0);
    let color_space = color_space.clone();
    let bitmap = call.alloc_object("Landroid/graphics/Bitmap;");
    for (field, value) in [
        (bitmap_int_field("width"), DexValue::Int(width)),
        (bitmap_int_field("height"), DexValue::Int(height)),
        (
            bitmap_object_field("displayMetrics", "Landroid/util/DisplayMetrics;"),
            display_metrics,
        ),
        (
            bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
            config,
        ),
        (bitmap_bool_field("mutable"), DexValue::Int(mutable)),
        (
            bitmap_object_field("colorSpace", "Landroid/graphics/ColorSpace;"),
            color_space,
        ),
    ] {
        if !call.write_field(&bitmap, &field, value) {
            return Ok(None);
        }
    }

    Ok(Some(DexExecutionResult::Value(bitmap)))
}

fn prepare_to_draw(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#eraseColor
fn erase_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap, DexValue::Int(color)]) = call.args() else {
        return Ok(None);
    };
    let bitmap = bitmap.clone();
    let argb_val = *color as u32;
    if ensure_bitmap_pixels(call, &bitmap).is_none() {
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = call.value_identity_key(&bitmap);
    if let Some(decoded) = call.graphics_mut().bitmap_pixels.get_mut(&key) {
        decoded.argb.fill(argb_val);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#createScaledBitmap
fn create_scaled_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([src, DexValue::Int(dst_w), DexValue::Int(dst_h), DexValue::Int(_filter)]) =
        call.args()
    else {
        return Ok(None);
    };
    if *dst_w <= 0 || *dst_h <= 0 {
        return Ok(None);
    }
    let src = src.clone();
    let scaled = scaled_bitmap_copy(call, &src, *dst_w as u32, *dst_h as u32);
    Ok(Some(DexExecutionResult::Value(scaled)))
}

pub(crate) fn scaled_bitmap_copy(
    call: &FrameworkCall<'_>,
    src: &DexValue,
    dst_w: u32,
    dst_h: u32,
) -> DexValue {
    let config = call
        .read_field(
            src,
            &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
        )
        .unwrap_or_else(|| {
            DexValue::Reference(Rc::from("Landroid/graphics/Bitmap$Config;.ARGB_8888"))
        });

    let scaled = if let Some((src_w, src_h, src_pixels)) = ensure_bitmap_pixels(call, src) {
        let mut out = vec![0u32; (dst_w as usize).saturating_mul(dst_h as usize)];
        for y in 0..dst_h {
            let sy =
                ((y as u64) * (src_h as u64) / (dst_h as u64)).min((src_h - 1) as u64) as usize;
            for x in 0..dst_w {
                let sx =
                    ((x as u64) * (src_w as u64) / (dst_w as u64)).min((src_w - 1) as u64) as usize;
                out[(y as usize) * (dst_w as usize) + (x as usize)] =
                    src_pixels[sy * (src_w as usize) + sx];
            }
        }
        out
    } else {
        vec![0u32; (dst_w as usize).saturating_mul(dst_h as usize)]
    };

    let dst = call.alloc_object("Landroid/graphics/Bitmap;");
    call.write_field(
        &dst,
        &bitmap_int_field("width"),
        DexValue::Int(dst_w as i32),
    );
    call.write_field(
        &dst,
        &bitmap_int_field("height"),
        DexValue::Int(dst_h as i32),
    );
    call.write_field(
        &dst,
        &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
        config,
    );
    call.write_field(&dst, &bitmap_bool_field("hasAlpha"), DexValue::Int(1));
    let key = call.value_identity_key(&dst);
    let encoded = encode_argb_png(dst_w, dst_h, &scaled);
    let mut graphics = call.graphics_mut();
    if let Some(bytes) = encoded {
        graphics.bitmap_encoded_images.insert(key.clone(), bytes);
    }
    graphics.bitmap_pixels.insert(
        key,
        crate::framework::state::DecodedBitmapPixels {
            width: dst_w,
            height: dst_h,
            argb: scaled,
            painted: None,
        },
    );
    drop(graphics);
    dst
}

fn get_dimension(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let field_name = match call.method().name.as_str() {
        "getWidth" => "width",
        "getHeight" => "height",
        _ => return Ok(None),
    };
    let value = call
        .read_field(&args[0], &bitmap_int_field(field_name))
        .unwrap_or(DexValue::Int(0));
    let DexValue::Int(value) = value else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(value.max(0))))
}

fn get_config(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 1 || !call.value_is_object_like(&args[0]) {
        return Ok(None);
    }
    let config = call
        .read_field(
            &args[0],
            &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
        )
        .unwrap_or_else(|| {
            DexValue::Reference(Rc::from("Landroid/graphics/Bitmap$Config;.ARGB_8888"))
        });
    Ok(Some(DexExecutionResult::Value(config)))
}

pub(crate) fn bitmap_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn bitmap_bool_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn bitmap_object_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

pub(crate) fn decode_encoded_bitmap_argb(bytes: &[u8]) -> Option<(u32, u32, Vec<u32>)> {
    let data = skia_safe::Data::new_copy(bytes);
    let image = skia_safe::Image::from_encoded(data)?;
    let width = u32::try_from(image.width()).ok()?;
    let height = u32::try_from(image.height()).ok()?;
    let info = skia_safe::ImageInfo::new(
        (image.width(), image.height()),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    let row_bytes = (width as usize).checked_mul(4)?;
    let mut rgba = vec![0u8; row_bytes.checked_mul(height as usize)?];
    if !image.read_pixels(
        &info,
        &mut rgba,
        row_bytes,
        (0, 0),
        skia_safe::image::CachingHint::Disallow,
    ) {
        return None;
    }
    let mut argb = Vec::with_capacity((width as usize) * (height as usize));
    for px in rgba.chunks_exact(4) {
        let r = u32::from(px[0]);
        let g = u32::from(px[1]);
        let b = u32::from(px[2]);
        let a = u32::from(px[3]);
        argb.push((a << 24) | (r << 16) | (g << 8) | b);
    }
    Some((width, height, argb))
}

pub(crate) fn encode_argb_png(width: u32, height: u32, argb: &[u32]) -> Option<Vec<u8>> {
    let mut rgba = Vec::with_capacity(argb.len().checked_mul(4)?);
    for pixel in argb {
        rgba.extend_from_slice(&[
            (pixel >> 16) as u8,
            (pixel >> 8) as u8,
            *pixel as u8,
            (pixel >> 24) as u8,
        ]);
    }
    let info = skia_safe::ImageInfo::new(
        (i32::try_from(width).ok()?, i32::try_from(height).ok()?),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    let image = skia_safe::images::raster_from_data(
        &info,
        skia_safe::Data::new_copy(&rgba),
        (width as usize).checked_mul(4)?,
    )?;
    let encoded = image.encode(None, skia_safe::EncodedImageFormat::PNG, 100)?;
    Some(encoded.as_bytes().to_vec())
}

pub(crate) fn ensure_bitmap_pixels(
    call: &FrameworkCall<'_>,
    bitmap: &DexValue,
) -> Option<(u32, u32, Vec<u32>)> {
    let (width, height, mut argb) = load_bitmap_pixels(call, bitmap)?;
    let key = call.value_identity_key(bitmap);
    let pending = {
        let graphics = call.graphics();
        let painted = graphics
            .bitmap_pixels
            .get(&key)
            .and_then(|decoded| decoded.painted.as_ref());
        runtime_bitmap_unpainted_canvas_ops(call.vm(), &graphics, bitmap, painted)
    };
    if let Some((painted, ops)) = pending {
        crate::skia_renderer::paint_runtime_canvas_ops_on_argb((width, height), &mut argb, &ops)?;
        if let Some(decoded) = call.graphics_mut().bitmap_pixels.get_mut(&key) {
            decoded.argb.clone_from(&argb);
            decoded.painted = Some(painted);
        }
    }
    Some((width, height, argb))
}

fn load_bitmap_pixels(call: &FrameworkCall<'_>, bitmap: &DexValue) -> Option<(u32, u32, Vec<u32>)> {
    let key = call.value_identity_key(bitmap);
    if let Some(decoded) = call.graphics().bitmap_pixels.get(&key) {
        return Some((decoded.width, decoded.height, decoded.argb.clone()));
    }
    let encoded = call.graphics().bitmap_encoded_images.get(&key).cloned();
    if let Some(bytes) = encoded {
        if let Some((width, height, argb)) = decode_encoded_bitmap_argb(&bytes) {
            call.graphics_mut().bitmap_pixels.insert(
                key,
                crate::framework::state::DecodedBitmapPixels {
                    width,
                    height,
                    argb: argb.clone(),
                    painted: None,
                },
            );
            return Some((width, height, argb));
        }
    }
    let width = match call.read_field(bitmap, &bitmap_int_field("width")) {
        Some(DexValue::Int(w)) if w > 0 => w as u32,
        _ => return None,
    };
    let height = match call.read_field(bitmap, &bitmap_int_field("height")) {
        Some(DexValue::Int(h)) if h > 0 => h as u32,
        _ => return None,
    };
    let count = (width as usize).checked_mul(height as usize)?;
    let argb = vec![0u32; count];
    call.graphics_mut().bitmap_pixels.insert(
        key,
        crate::framework::state::DecodedBitmapPixels {
            width,
            height,
            argb: argb.clone(),
            painted: None,
        },
    );
    Some((width, height, argb))
}

// cite: frameworks-base Bitmap.java#getPixels
fn get_pixels(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [bitmap, pixels, DexValue::Int(offset), DexValue::Int(stride), DexValue::Int(x), DexValue::Int(y), DexValue::Int(width), DexValue::Int(height)],
    ) = call.args()
    else {
        return Ok(None);
    };
    if !call.value_is_object_like(bitmap) {
        return Ok(None);
    }
    if matches!(pixels, DexValue::Null) {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    if *width == 0 || *height == 0 {
        return Ok(Some(DexExecutionResult::Void));
    }
    if *x < 0 || *y < 0 || *width < 0 || *height < 0 || *offset < 0 || stride.abs() < *width {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some((bmp_w, bmp_h, argb)) = ensure_bitmap_pixels(call, bitmap) else {
        return Ok(None);
    };
    let (x_u, y_u, w_u, h_u) = (*x as u32, *y as u32, *width as u32, *height as u32);
    if x_u.saturating_add(w_u) > bmp_w || y_u.saturating_add(h_u) > bmp_h {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some(arr_len) = call.vm().array_len(pixels) else {
        return Ok(None);
    };
    let mut dst_row = *offset as isize;
    for row in 0..h_u {
        let src_row_start = ((y_u + row) as usize) * (bmp_w as usize) + (x_u as usize);
        for col in 0..w_u as usize {
            let dst_idx = dst_row + (col as isize);
            if dst_idx < 0 || (dst_idx as usize) >= arr_len {
                let ex = call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;");
                return Ok(Some(DexExecutionResult::Throw(ex)));
            }
            call.vm().array_set(
                pixels,
                dst_idx as usize,
                DexValue::Int(argb[src_row_start + col] as i32),
            );
        }
        dst_row += *stride as isize;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#copyPixelsToBuffer
fn copy_pixels_to_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap, buffer]) = call.args() else {
        return Ok(None);
    };
    let Some((_, _, argb)) = ensure_bitmap_pixels(call, bitmap) else {
        return Ok(None);
    };
    let bytes: Vec<u8> = argb
        .iter()
        .flat_map(|pixel| {
            let [a, r, g, b] = pixel.to_be_bytes();
            let premultiply = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
            [premultiply(r), premultiply(g), premultiply(b), a]
        })
        .collect();
    let key = call.value_identity_key(buffer);
    crate::framework::java::nio::buffer::sync_backing_in(call, &key);
    let mut nio = call.nio_mut();
    let Some(buf) = nio.buffers.get_mut(&key) else {
        return Ok(None);
    };
    let size = buf.kind.element_size();
    if buf.remaining() * size < bytes.len() {
        drop(nio);
        let ex = call.alloc_object("Ljava/lang/RuntimeException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let start = buf.byte_offset + buf.position * size;
    match buf.storage.borrow_mut().get_mut(start..start + bytes.len()) {
        Some(target) => target.copy_from_slice(&bytes),
        None => return Ok(None),
    }
    buf.position += bytes.len() / size;
    drop(nio);
    crate::framework::java::nio::buffer::sync_backing_out(call, &key);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#getPixel
fn get_pixel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap, DexValue::Int(x), DexValue::Int(y)]) = call.args() else {
        return Ok(None);
    };
    let Some((bmp_w, bmp_h, argb)) = ensure_bitmap_pixels(call, bitmap) else {
        return Ok(None);
    };
    if *x < 0 || *y < 0 || (*x as u32) >= bmp_w || (*y as u32) >= bmp_h {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let idx = (*y as usize) * (bmp_w as usize) + (*x as usize);
    Ok(Some(DexExecutionResult::Int(argb[idx] as i32)))
}

// cite: frameworks-base Bitmap.java#setPixel
fn set_pixel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap, DexValue::Int(x), DexValue::Int(y), DexValue::Int(color)]) = call.args()
    else {
        return Ok(None);
    };
    let Some((bmp_w, bmp_h, _)) = ensure_bitmap_pixels(call, bitmap) else {
        return Ok(None);
    };
    if *x < 0 || *y < 0 || (*x as u32) >= bmp_w || (*y as u32) >= bmp_h {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let key = call.value_identity_key(bitmap);
    if let Some(decoded) = call.graphics_mut().bitmap_pixels.get_mut(&key) {
        let idx = (*y as usize) * (bmp_w as usize) + (*x as usize);
        decoded.argb[idx] = *color as u32;
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#setPixels
fn set_pixels(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [bitmap, pixels, DexValue::Int(offset), DexValue::Int(stride), DexValue::Int(x), DexValue::Int(y), DexValue::Int(width), DexValue::Int(height)],
    ) = call.args()
    else {
        return Ok(None);
    };
    if *width == 0 || *height == 0 {
        return Ok(Some(DexExecutionResult::Void));
    }
    if *x < 0 || *y < 0 || *width < 0 || *height < 0 || *offset < 0 || stride.abs() < *width {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some((bmp_w, bmp_h, _)) = ensure_bitmap_pixels(call, bitmap) else {
        return Ok(None);
    };
    let (x_u, y_u, w_u, h_u) = (*x as u32, *y as u32, *width as u32, *height as u32);
    if x_u.saturating_add(w_u) > bmp_w || y_u.saturating_add(h_u) > bmp_h {
        let ex = call.alloc_object("Ljava/lang/IllegalArgumentException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    }
    let Some(arr_len) = call.vm().array_len(pixels) else {
        return Ok(None);
    };
    let mut rows = Vec::with_capacity((w_u as usize) * (h_u as usize));
    let mut src_row = *offset as isize;
    for _ in 0..h_u {
        for col in 0..w_u as usize {
            let src_idx = src_row + (col as isize);
            if src_idx < 0 || (src_idx as usize) >= arr_len {
                let ex = call.alloc_object("Ljava/lang/ArrayIndexOutOfBoundsException;");
                return Ok(Some(DexExecutionResult::Throw(ex)));
            }
            let color = match call.vm().array_get(pixels, src_idx as usize) {
                Some(DexValue::Int(c)) => c as u32,
                _ => 0,
            };
            rows.push(color);
        }
        src_row += *stride as isize;
    }
    let key = call.value_identity_key(bitmap);
    if let Some(decoded) = call.graphics_mut().bitmap_pixels.get_mut(&key) {
        let mut cursor = 0usize;
        for row in 0..h_u {
            let dst_row_start = ((y_u + row) as usize) * (bmp_w as usize) + (x_u as usize);
            for col in 0..w_u as usize {
                decoded.argb[dst_row_start + col] = rows[cursor];
                cursor += 1;
            }
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#recycle
fn recycle_bitmap(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(bitmap) {
        return Ok(None);
    }
    let key = call.value_identity_key(bitmap);
    {
        let mut graphics = call.graphics_mut();
        graphics.bitmap_pixels.remove(&key);
        graphics.bitmap_encoded_images.remove(&key);
    }
    call.write_field(bitmap, &bitmap_bool_field("recycled"), DexValue::Int(1));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Bitmap.java#isRecycled
fn is_recycled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(bitmap) {
        return Ok(None);
    }
    let recycled = matches!(
        call.read_field(bitmap, &bitmap_bool_field("recycled")),
        Some(DexValue::Int(v)) if v != 0
    );
    Ok(Some(DexExecutionResult::Int(i32::from(recycled))))
}

// cite: frameworks-base Bitmap.java#hasAlpha
fn is_premultiplied(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn has_alpha(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(bitmap) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(i32::from(bitmap_has_alpha(
        call, bitmap,
    )))))
}

pub(crate) fn bitmap_has_alpha(call: &FrameworkCall<'_>, bitmap: &DexValue) -> bool {
    !matches!(
        call.read_field(
            bitmap,
            &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;")
        ),
        Some(DexValue::Reference(r)) if r.ends_with(".RGB_565")
    )
}

// cite: frameworks-base Bitmap.java#getRowBytes
fn get_row_bytes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap]) = call.args() else {
        return Ok(None);
    };
    let width = match call.read_field(bitmap, &bitmap_int_field("width")) {
        Some(DexValue::Int(w)) => w.max(0),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(width.saturating_mul(4))))
}

// cite: frameworks-base Bitmap.java#getByteCount
fn get_byte_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([bitmap]) = call.args() else {
        return Ok(None);
    };
    let width = match call.read_field(bitmap, &bitmap_int_field("width")) {
        Some(DexValue::Int(w)) => w.max(0),
        _ => 0,
    };
    let height = match call.read_field(bitmap, &bitmap_int_field("height")) {
        Some(DexValue::Int(h)) => h.max(0),
        _ => 0,
    };
    Ok(Some(DexExecutionResult::Int(
        width.saturating_mul(height).saturating_mul(4),
    )))
}
