use crate::binary_xml::XmlValue;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::prelude::*;
use crate::framework::FrameworkCall;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DrawablePadding {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
    pub(crate) has_padding: bool,
}

// cite: frameworks-base Drawable.java#getPadding
pub(super) const NO_PADDING: DrawablePadding = DrawablePadding {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
    has_padding: false,
};

const GENERIC_DRAWABLE: &str = "Landroid/graphics/drawable/Drawable;";
const BITMAP_DRAWABLE: &str = "Landroid/graphics/drawable/BitmapDrawable;";
const COLOR_DRAWABLE: &str = "Landroid/graphics/drawable/ColorDrawable;";
const VECTOR_DRAWABLE: &str = "Landroid/graphics/drawable/VectorDrawable;";
const ANIMATED_VECTOR_DRAWABLE: &str = "Landroid/graphics/drawable/AnimatedVectorDrawable;";
const GRADIENT_DRAWABLE: &str = "Landroid/graphics/drawable/GradientDrawable;";
const INSET_DRAWABLE: &str = "Landroid/graphics/drawable/InsetDrawable;";
const LAYER_DRAWABLE: &str = "Landroid/graphics/drawable/LayerDrawable;";
const STATE_LIST_DRAWABLE: &str = "Landroid/graphics/drawable/StateListDrawable;";
const ANIMATED_STATE_LIST_DRAWABLE: &str = "Landroid/graphics/drawable/AnimatedStateListDrawable;";

fn inset_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: INSET_DRAWABLE.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base Drawable.java#getPadding
    // cite: frameworks-base BitmapDrawable.java#BitmapDrawable
    // cite: frameworks-base ColorDrawable.java#ColorDrawable
    // cite: frameworks-base VectorDrawable.java#VectorDrawable
    // cite: frameworks-base AnimatedVectorDrawable.java#AnimatedVectorDrawable
    pub(crate) fn drawable_padding(&self, drawable: &DexValue) -> Option<DrawablePadding> {
        let descriptor = value_class_descriptor(drawable)?;
        match descriptor {
            INSET_DRAWABLE => self.inset_drawable_padding(drawable),
            GRADIENT_DRAWABLE => self.gradient_drawable_padding(drawable),
            BITMAP_DRAWABLE => self.bitmap_drawable_padding(drawable),
            LAYER_DRAWABLE => self.layer_drawable_padding(drawable),
            STATE_LIST_DRAWABLE | ANIMATED_STATE_LIST_DRAWABLE => {
                self.state_list_drawable_padding(drawable)
            }
            COLOR_DRAWABLE | VECTOR_DRAWABLE | ANIMATED_VECTOR_DRAWABLE => Some(NO_PADDING),
            GENERIC_DRAWABLE => match drawable {
                DexValue::Object(_) => Some(NO_PADDING),
                _ => None,
            },
            _ => None,
        }
    }

    // cite: frameworks-base DrawableWrapper.java#getPadding
    // cite: frameworks-base InsetDrawable.java#getPadding, getInsets
    pub(crate) fn inset_drawable_padding(&self, drawable: &DexValue) -> Option<DrawablePadding> {
        let wrapped = self.read_stored_instance_field(
            drawable,
            &inset_field("mDrawable", "Landroid/graphics/drawable/Drawable;"),
        )?;
        if matches!(wrapped, DexValue::Null | DexValue::Int(0)) {
            return None;
        }
        let inner = self.drawable_padding(&wrapped)?;

        for name in [
            "mInsetLeftFraction",
            "mInsetTopFraction",
            "mInsetRightFraction",
            "mInsetBottomFraction",
        ] {
            match self.read_stored_instance_field(drawable, &inset_field(name, "F")) {
                None => {}
                Some(DexValue::Float(fraction)) if fraction == 0.0 => {}
                Some(_) => return None,
            }
        }

        let read_inset = |name: &str| -> i32 {
            match self.read_stored_instance_field(drawable, &inset_field(name, "I")) {
                Some(DexValue::Int(value)) => value,
                _ => 0,
            }
        };
        let left = read_inset("mInsetLeft");
        let top = read_inset("mInsetTop");
        let right = read_inset("mInsetRight");
        let bottom = read_inset("mInsetBottom");

        Some(DrawablePadding {
            left: inner.left.wrapping_add(left),
            top: inner.top.wrapping_add(top),
            right: inner.right.wrapping_add(right),
            bottom: inner.bottom.wrapping_add(bottom),
            has_padding: inner.has_padding || (left | right | top | bottom) != 0,
        })
    }

    // cite: frameworks-base GradientDrawable.java#getPadding, inflateChildElements, updateGradientDrawablePadding
    pub(crate) fn gradient_drawable_padding(&self, drawable: &DexValue) -> Option<DrawablePadding> {
        let DexValue::Reference(_) = drawable else {
            return Some(NO_PADDING);
        };
        let resource_id =
            crate::framework::android::app::impls::drawable_resource_id_from_value(drawable)?;
        let apk = self.cached_apk()?;
        let resource = self.resolve_resource_file(resource_id).ok()??;
        let events = apk.read_xml_events(&resource.path).ok()?;
        let padding_element = events.iter().find_map(|event| match event {
            XmlEvent::Start(element) if element.name == "padding" => Some(element),
            _ => None,
        });
        let Some(element) = padding_element else {
            return Some(NO_PADDING);
        };
        let offset = |name: &str| -> Option<i32> {
            match element.attribute(name).map(|attribute| &attribute.value) {
                None => Some(0),
                Some(XmlValue::Dimension(value)) => Some(
                    crate::framework::android::view::impls::helpers::android_complex_dimension_to_pixel_offset(*value),
                ),
                Some(XmlValue::Reference(id)) => self
                    .resolve_dimension_resource_px(*id)
                    .ok()?
                    .map(|pixels| pixels as i32),
                Some(_) => None,
            }
        };
        Some(DrawablePadding {
            left: offset("left")?,
            top: offset("top")?,
            right: offset("right")?,
            bottom: offset("bottom")?,
            has_padding: true,
        })
    }

    // cite: frameworks-base BitmapDrawable.java#BitmapDrawable
    // cite: frameworks-base NinePatchDrawable.java#getPadding
    pub(crate) fn bitmap_drawable_padding(&self, drawable: &DexValue) -> Option<DrawablePadding> {
        let DexValue::Object(_) = drawable else {
            return Some(NO_PADDING);
        };
        let bitmap = self.read_stored_instance_field(drawable, &bitmap_drawable_bitmap_field())?;
        let bitmap_key = map_identity_key(&bitmap);
        let graphics = self.framework().graphics.borrow();
        let encoded = graphics.bitmap_encoded_images.get(&bitmap_key)?;
        const NINE_PATCH_CHUNK: &[u8] = b"npTc";
        if encoded
            .windows(NINE_PATCH_CHUNK.len())
            .any(|window| window == NINE_PATCH_CHUNK)
        {
            return None;
        }
        Some(NO_PADDING)
    }
}

fn write_padding_into_rect(
    call: &mut FrameworkCall<'_>,
    rect: &DexValue,
    padding: DrawablePadding,
) -> Option<()> {
    for (name, value) in [
        ("left", padding.left),
        ("top", padding.top),
        ("right", padding.right),
        ("bottom", padding.bottom),
    ] {
        if !call
            .vm()
            .write_stored_instance_field(rect, &rect_int_field(name), DexValue::Int(value))
        {
            return None;
        }
    }
    Some(())
}

fn get_padding_with(
    call: &mut FrameworkCall<'_>,
    padding_of: fn(&dyn FrameworkVm, &DexValue) -> Option<DrawablePadding>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, rect]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let receiver = receiver.clone();
    let rect = rect.clone();
    if matches!(rect, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(padding) = padding_of(call.vm(), &receiver) else {
        return Ok(None);
    };
    if write_padding_into_rect(call, &rect, padding).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Int(i32::from(
        padding.has_padding,
    ))))
}

// cite: frameworks-base Drawable.java#getPadding
pub(super) fn drawable_get_padding(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    get_padding_with(call, |_vm, receiver| match receiver {
        DexValue::Reference(_) => None,
        _ => Some(NO_PADDING),
    })
}

// cite: frameworks-base BitmapDrawable.java#BitmapDrawable
// cite: frameworks-base NinePatchDrawable.java#getPadding
pub(super) fn bitmap_drawable_get_padding(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    get_padding_with(call, |vm, receiver| vm.bitmap_drawable_padding(receiver))
}

// cite: frameworks-base GradientDrawable.java#getPadding
pub(super) fn gradient_drawable_get_padding(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    get_padding_with(call, |vm, receiver| vm.gradient_drawable_padding(receiver))
}

// cite: frameworks-base InsetDrawable.java#getPadding
pub(super) fn inset_drawable_get_padding(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    get_padding_with(call, |vm, receiver| vm.inset_drawable_padding(receiver))
}

// cite: frameworks-base LayerDrawable.java#getPadding
pub(super) fn layer_drawable_get_padding(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    get_padding_with(call, |vm, receiver| vm.layer_drawable_padding(receiver))
}

// cite: frameworks-base DrawableContainer.java#getPadding
pub(super) fn state_list_drawable_get_padding(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    get_padding_with(call, |vm, receiver| {
        vm.state_list_drawable_padding(receiver)
    })
}
