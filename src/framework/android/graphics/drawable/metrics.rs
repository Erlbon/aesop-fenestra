use super::padding::{DrawablePadding, NO_PADDING};
use super::{
    drawable_callback_field, drawable_tint_list_field, inset_drawable_field, layer_drawables_field,
};
use crate::binary_xml::{XmlStartElement, XmlValue};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::android::content::res::color_state_list::{
    color_state_list_is_stateful, state_set_matches,
};
use crate::framework::android::graphics::insets::new_insets;
use crate::framework::android::view::impls::helpers::{
    android_complex_dimension_to_pixel_offset, android_complex_dimension_to_pixel_size,
};
use crate::framework::prelude::*;
use crate::framework::FrameworkCall;

const NO_INTRINSIC_SIZE: (i32, i32) = (-1, -1);

struct DrawableContainer {
    children: Vec<DexValue>,
    current: Option<DexValue>,
    variable_padding: bool,
    constant_size: bool,
}

impl dyn FrameworkVm + '_ {
    fn drawable_resource_elements(&self, drawable: &DexValue) -> Option<Vec<XmlStartElement>> {
        let DexValue::Reference(_) = drawable else {
            return None;
        };
        let resource_id =
            crate::framework::android::app::impls::drawable_resource_id_from_value(drawable)?;
        let resource = self.resolve_resource_file(resource_id).ok()??;
        let apk = self.cached_apk()?;
        let events = apk.read_xml_events(&resource.path).ok()?;
        Some(
            events
                .iter()
                .filter_map(|event| match event {
                    XmlEvent::Start(element) => Some(element.clone()),
                    XmlEvent::End(_) => None,
                })
                .collect(),
        )
    }

    fn drawable_dimension(
        &self,
        element: &XmlStartElement,
        name: &str,
        from_complex: fn(u32) -> i32,
        default: i32,
    ) -> Option<i32> {
        match element.attribute(name).map(|attribute| &attribute.value) {
            None => Some(default),
            Some(XmlValue::Dimension(value)) => Some(from_complex(*value)),
            Some(XmlValue::Reference(id)) => self
                .resolve_dimension_resource_px(*id)
                .ok()?
                .map(|pixels| pixels as i32),
            Some(_) => None,
        }
    }

    // cite: frameworks-base StateListDrawable.java#inflateChildElements, extractStateSet, onStateChange
    // cite: frameworks-base AnimatedStateListDrawable.java#parseItem, parseTransition
    fn drawable_container(&self, drawable: &DexValue) -> Option<DrawableContainer> {
        let elements = self.drawable_resource_elements(drawable)?;
        let (root, children) = elements.split_first()?;
        let mut items = Vec::new();
        let mut transitions = Vec::new();
        for child in children {
            let XmlValue::Reference(id) = child.attribute("drawable")?.value else {
                return None;
            };
            let value = self.drawable_resource_value(id);
            if child.name != "item" {
                transitions.push(value);
                continue;
            }
            let state_spec: Vec<i32> = child
                .attributes
                .iter()
                .filter_map(|attribute| {
                    let XmlValue::Boolean(on) = attribute.value else {
                        return None;
                    };
                    let id = self.state_attribute_id(&attribute.name)? as i32;
                    Some(if on { id } else { -id })
                })
                .collect();
            items.push((state_spec, value));
        }
        let state: Vec<i32> = self
            .read_stored_instance_field(drawable, &drawable_state_field())
            .and_then(|state| self.array_to_vec(&state))
            .unwrap_or_default()
            .iter()
            .filter_map(|value| match value {
                DexValue::Int(state) => Some(*state),
                _ => None,
            })
            .collect();
        let matching = |state: &[i32]| {
            items
                .iter()
                .find(|(spec, _)| state_set_matches(spec, Some(state)))
                .map(|(_, value)| value.clone())
        };
        let current = matching(&state).or_else(|| matching(&[]));
        let flag = |name: &str| {
            root.attribute(name)
                .is_some_and(|attribute| matches!(attribute.value, XmlValue::Boolean(true)))
        };
        Some(DrawableContainer {
            current,
            variable_padding: flag("variablePadding"),
            constant_size: flag("constantSize"),
            children: items
                .into_iter()
                .map(|(_, value)| value)
                .chain(transitions)
                .collect(),
        })
    }

    fn drawable_layers(&self, drawable: &DexValue) -> Option<Vec<DexValue>> {
        let layers = self.read_stored_instance_field(drawable, &layer_drawables_field())?;
        let mut layers = self.array_to_vec(&layers)?;
        layers.retain(dex_value_is_object_like);
        Some(layers)
    }

    // cite: frameworks-base DrawableContainer.java#getPadding, getConstantPadding, setVariablePadding
    pub(super) fn state_list_drawable_padding(
        &self,
        drawable: &DexValue,
    ) -> Option<DrawablePadding> {
        let container = self.drawable_container(drawable)?;
        let sources = if container.variable_padding {
            container.current.into_iter().collect()
        } else {
            container.children
        };
        let mut result = NO_PADDING;
        for source in &sources {
            let padding = self.drawable_padding(source)?;
            result = DrawablePadding {
                left: result.left.max(padding.left),
                top: result.top.max(padding.top),
                right: result.right.max(padding.right),
                bottom: result.bottom.max(padding.bottom),
                has_padding: result.has_padding || padding.has_padding,
            };
        }
        Some(result)
    }

    // cite: frameworks-base LayerDrawable.java#getPadding, computeNestedPadding
    pub(super) fn layer_drawable_padding(&self, drawable: &DexValue) -> Option<DrawablePadding> {
        let mut result = NO_PADDING;
        for layer in self.drawable_layers(drawable)? {
            let padding = self.drawable_padding(&layer)?;
            result.left += padding.left;
            result.top += padding.top;
            result.right += padding.right;
            result.bottom += padding.bottom;
        }
        result.has_padding = [result.left, result.top, result.right, result.bottom]
            .iter()
            .any(|side| *side != 0);
        Some(result)
    }

    // cite: frameworks-base Drawable.java#getIntrinsicWidth, getIntrinsicHeight
    // cite: frameworks-base VectorDrawable.java#getIntrinsicWidth, getIntrinsicHeight
    // cite: frameworks-base GradientDrawable.java#getIntrinsicWidth, getIntrinsicHeight
    // cite: frameworks-base BitmapDrawable.java#getIntrinsicWidth, getIntrinsicHeight
    // cite: frameworks-base DrawableContainer.java#getIntrinsicWidth, getIntrinsicHeight, computeConstantSize
    // cite: frameworks-base LayerDrawable.java#getIntrinsicWidth, getIntrinsicHeight
    fn drawable_intrinsic_size(&self, drawable: &DexValue) -> Option<(i32, i32)> {
        let descriptor = value_class_descriptor(drawable)?;
        let largest = |sizes: Vec<(i32, i32)>| {
            sizes
                .into_iter()
                .fold(NO_INTRINSIC_SIZE, |(width, height), size| {
                    (width.max(size.0), height.max(size.1))
                })
        };
        match descriptor.strip_prefix("Landroid/graphics/drawable/") {
            Some("VectorDrawable;") => {
                let elements = self.drawable_resource_elements(drawable)?;
                let size = |name| {
                    self.drawable_dimension(
                        elements.first()?,
                        name,
                        android_complex_dimension_to_pixel_offset,
                        0,
                    )
                };
                Some((size("width")?, size("height")?))
            }
            Some("GradientDrawable;") => {
                if matches!(drawable, DexValue::Object(_)) {
                    return Some(NO_INTRINSIC_SIZE);
                }
                let elements = self.drawable_resource_elements(drawable)?;
                let Some(element) = elements.iter().find(|element| element.name == "size") else {
                    return Some(NO_INTRINSIC_SIZE);
                };
                let size = |name| {
                    self.drawable_dimension(
                        element,
                        name,
                        android_complex_dimension_to_pixel_size,
                        -1,
                    )
                };
                Some((size("width")?, size("height")?))
            }
            Some("BitmapDrawable;") => {
                let bitmap =
                    self.read_stored_instance_field(drawable, &bitmap_drawable_bitmap_field())?;
                let size = |name| match self
                    .read_stored_instance_field(&bitmap, &bitmap_int_field(name))
                {
                    Some(DexValue::Int(pixels)) => Some(pixels),
                    _ => None,
                };
                Some((size("width")?, size("height")?))
            }
            Some("StateListDrawable;" | "AnimatedStateListDrawable;") => {
                let container = self.drawable_container(drawable)?;
                let sources = if container.constant_size {
                    container.children
                } else {
                    container.current.into_iter().collect()
                };
                let sizes: Option<Vec<_>> = sources
                    .iter()
                    .map(|source| self.drawable_intrinsic_size(source))
                    .collect();
                Some(largest(sizes?))
            }
            Some("LayerDrawable;") => {
                let mut padding = (0, 0);
                let mut sizes = Vec::new();
                for layer in self.drawable_layers(drawable)? {
                    let (width, height) = self.drawable_intrinsic_size(&layer)?;
                    let padded = |size: i32, padding| if size < 0 { -1 } else { size + padding };
                    sizes.push((padded(width, padding.0), padded(height, padding.1)));
                    let layer_padding = self.drawable_padding(&layer)?;
                    padding.0 += layer_padding.left + layer_padding.right;
                    padding.1 += layer_padding.top + layer_padding.bottom;
                }
                Some(largest(sizes))
            }
            Some("ColorDrawable;") => Some(NO_INTRINSIC_SIZE),
            Some(_) => None,
            None => Some(NO_INTRINSIC_SIZE),
        }
    }

    // cite: frameworks-base Drawable.java#getOpticalInsets
    // cite: frameworks-base DrawableContainer.java#getOpticalInsets
    // cite: frameworks-base VectorDrawable.java#getOpticalInsets, updateStateFromTypedArray
    // cite: frameworks-base GradientDrawable.java#getOpticalInsets, updateStateFromTypedArray
    fn drawable_optical_insets(&self, drawable: &DexValue) -> Option<[i32; 4]> {
        let descriptor = value_class_descriptor(drawable)?;
        match descriptor.strip_prefix("Landroid/graphics/drawable/") {
            Some("StateListDrawable;" | "AnimatedStateListDrawable;") => {
                match self.drawable_container(drawable)?.current {
                    Some(current) => self.drawable_optical_insets(&current),
                    None => Some([0; 4]),
                }
            }
            Some("VectorDrawable;" | "GradientDrawable;")
                if matches!(drawable, DexValue::Reference(_)) =>
            {
                let elements = self.drawable_resource_elements(drawable)?;
                let inset = |name| {
                    self.drawable_dimension(
                        elements.first()?,
                        name,
                        android_complex_dimension_to_pixel_offset,
                        0,
                    )
                };
                Some([
                    inset("opticalInsetLeft")?,
                    inset("opticalInsetTop")?,
                    inset("opticalInsetRight")?,
                    inset("opticalInsetBottom")?,
                ])
            }
            Some("GradientDrawable;" | "ColorDrawable;" | "LayerDrawable;") | None => Some([0; 4]),
            Some(_) => None,
        }
    }
}

fn color_resource_is_stateful(call: &FrameworkCall<'_>, resource_id: u32) -> Result<Option<bool>> {
    let result = call.vm().resources_get_color_state_list(&DexInvocation {
        kind: DexInvokeKind::Virtual,
        range: false,
        method_index: 0,
        argument_registers: Default::default(),
        arguments: [DexValue::Null, DexValue::Int(resource_id as i32)]
            .into_iter()
            .collect(),
    })?;
    Ok(match result {
        Some(DexExecutionResult::Value(colors)) => {
            Some(color_state_list_is_stateful(call, &colors))
        }
        _ => None,
    })
}

fn drawable_resource_colors_are_stateful(
    call: &FrameworkCall<'_>,
    drawable: &DexValue,
) -> Result<Option<bool>> {
    if matches!(drawable, DexValue::Object(_)) {
        return Ok(Some(false));
    }
    let Some(elements) = call.vm().drawable_resource_elements(drawable) else {
        return Ok(None);
    };
    for attribute in elements.iter().flat_map(|element| &element.attributes) {
        if !matches!(
            attribute.name.as_str(),
            "tint" | "fillColor" | "strokeColor" | "color"
        ) {
            continue;
        }
        let stateful = match attribute.value {
            XmlValue::Reference(id) => color_resource_is_stateful(call, id)?,
            XmlValue::AttributeReference(_) => None,
            _ => Some(false),
        };
        if stateful != Some(false) {
            return Ok(stateful);
        }
    }
    Ok(Some(false))
}

// cite: frameworks-base Drawable.java#isStateful
// cite: frameworks-base VectorDrawable.java#isStateful
// cite: frameworks-base GradientDrawable.java#isStateful
// cite: frameworks-base BitmapDrawable.java#isStateful
// cite: frameworks-base ColorDrawable.java#isStateful
// cite: frameworks-base LayerDrawable.java#isStateful
// cite: frameworks-base DrawableWrapper.java#isStateful
// cite: frameworks-base StateListDrawable.java#isStateful
// cite: frameworks-base RippleDrawable.java#isStateful
fn drawable_is_stateful(call: &FrameworkCall<'_>, drawable: &DexValue) -> Result<Option<bool>> {
    let Some(descriptor) = value_class_descriptor(drawable) else {
        return Ok(None);
    };
    let tint_is_stateful = || {
        call.read_field(drawable, &drawable_tint_list_field())
            .is_some_and(|tint| color_state_list_is_stateful(call, &tint))
    };
    match descriptor.strip_prefix("Landroid/graphics/drawable/") {
        Some("StateListDrawable;" | "AnimatedStateListDrawable;" | "RippleDrawable;") => {
            Ok(Some(true))
        }
        Some("VectorDrawable;" | "GradientDrawable;" | "ColorDrawable;") => {
            if tint_is_stateful() {
                return Ok(Some(true));
            }
            drawable_resource_colors_are_stateful(call, drawable)
        }
        Some("BitmapDrawable;") => Ok(Some(tint_is_stateful())),
        Some("LayerDrawable;") => {
            let Some(layers) = call.vm().drawable_layers(drawable) else {
                return Ok(None);
            };
            for layer in layers {
                let stateful = drawable_is_stateful(call, &layer)?;
                if stateful != Some(false) {
                    return Ok(stateful);
                }
            }
            Ok(Some(false))
        }
        Some("InsetDrawable;") => {
            let wrapped = call.read_field(
                drawable,
                &inset_drawable_field("mDrawable", "Landroid/graphics/drawable/Drawable;"),
            );
            match wrapped {
                Some(wrapped) => drawable_is_stateful(call, &wrapped),
                None => Ok(None),
            }
        }
        Some(_) => Ok(None),
        None => Ok(Some(false)),
    }
}

pub(super) fn is_stateful(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([drawable]) = call.args() else {
        return Ok(None);
    };
    Ok(drawable_is_stateful(call, drawable)?
        .map(|stateful| DexExecutionResult::Int(i32::from(stateful))))
}

pub(super) fn get_intrinsic_width(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([drawable]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_intrinsic_size(drawable)
        .map(|(width, _)| DexExecutionResult::Int(width)))
}

pub(super) fn get_intrinsic_height(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([drawable]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_intrinsic_size(drawable)
        .map(|(_, height)| DexExecutionResult::Int(height)))
}

pub(super) fn get_optical_insets(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([drawable]) = call.args() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .drawable_optical_insets(drawable)
        .map(|insets| DexExecutionResult::Value(new_insets(call, insets))))
}

// cite: frameworks-base LayerDrawable.java#LayerDrawable
pub(super) fn layer_drawable_init(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, layers]) = call.args() else {
        return Ok(None);
    };
    let Some(children) = call.vm().array_to_vec(layers) else {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    };
    let own_layers = call.vm().allocate_filled_array(
        "[Landroid/graphics/drawable/Drawable;".to_owned(),
        children.clone(),
    );
    call.write_field(receiver, &layer_drawables_field(), own_layers);
    for child in children
        .iter()
        .filter(|child| dex_value_is_object_like(child))
    {
        call.write_field(child, &drawable_callback_field(), receiver.clone());
    }
    Ok(Some(DexExecutionResult::Void))
}
