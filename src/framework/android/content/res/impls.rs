use crate::android_framework;
use crate::binary_xml::{self, XmlEvent};
use crate::resource_table;
use std::collections::{HashMap, HashSet};

use crate::framework::prelude::*;

pub(crate) const TYPED_VALUE_TYPE_REFERENCE: i32 = 0x01;
pub(crate) const TYPED_VALUE_TYPE_ATTRIBUTE: i32 = 0x02;
pub(crate) const TYPED_VALUE_TYPE_STRING: i32 = 0x03;
pub(crate) const TYPED_VALUE_TYPE_FLOAT: i32 = 0x04;
pub(crate) const TYPED_VALUE_TYPE_DIMENSION: i32 = 0x05;
pub(crate) const TYPED_VALUE_TYPE_FRACTION: i32 = 0x06;
pub(crate) const TYPED_VALUE_TYPE_INT_DEC: i32 = 0x10;
pub(crate) const TYPED_VALUE_TYPE_INT_HEX: i32 = 0x11;
pub(crate) const TYPED_VALUE_TYPE_INT_BOOLEAN: i32 = 0x12;
pub(crate) const TYPED_VALUE_TYPE_INT_COLOR_ARGB8: i32 = 0x1c;
const ANDROID_RESOURCE_NAMESPACE: &str = "http://schemas.android.com/apk/res/android";
pub(crate) const CONFIGURATION_TOUCHSCREEN_NOTOUCH: i32 = 1;
pub(crate) const CONFIGURATION_ORIENTATION_PORTRAIT: i32 = 1;
pub(crate) const CONFIGURATION_ORIENTATION_LANDSCAPE: i32 = 2;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ResolvedColorResource {
    Integer(u32),
    Complex,
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base Resources.java#getConfiguration
    pub(crate) fn current_configuration_ui_mode(&self) -> i32 {
        self.framework()
            .resources
            .borrow()
            .current_ui_mode
            .unwrap_or_else(|| self.config().android_configuration_ui_mode())
    }

    // cite: frameworks-base Configuration.java#UI_MODE_NIGHT_MASK, UI_MODE_NIGHT_NO, UI_MODE_NIGHT_YES
    pub(crate) fn set_system_night_mode(&self, dark: bool) -> bool {
        let mut resources = self.framework().resources.borrow_mut();
        if resources.explicit_ui_mode_override {
            return false;
        }
        let base = resources
            .current_ui_mode
            .unwrap_or_else(|| self.config().android_configuration_ui_mode());
        let night_bits = if dark { 0x20 } else { 0x10 };
        let updated = (base & !0x30) | night_bits;
        if resources.current_ui_mode == Some(updated) {
            return false;
        }
        resources.current_ui_mode = Some(updated);
        drop(resources);
        self.write_bootstrap_configuration_fields();
        self.framework().view.borrow_mut().request_draw_traversal();
        true
    }

    // cite: frameworks-base Resources.java#updateConfiguration
    // cite: frameworks-base ResourcesImpl.java#updateConfiguration
    pub(crate) fn resources_update_configuration(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let config = &invocation.arguments[1];
        if matches!(config, DexValue::Null | DexValue::Int(0)) {
            return Some(());
        }
        if !dex_value_is_object_like(config) {
            return None;
        }
        let new_ui_mode =
            match self.read_stored_instance_field(config, &configuration_ui_mode_field()) {
                Some(DexValue::Int(ui_mode)) if ui_mode != 0 => Some(ui_mode),
                _ => None,
            };
        if let Some(ui_mode) = new_ui_mode {
            let mut resources = self.framework().resources.borrow_mut();
            resources.current_ui_mode = Some(ui_mode);
            if (ui_mode & 0x30) != 0 {
                resources.explicit_ui_mode_override = true;
            }
        }
        let bootstrap = DexValue::Reference(std::rc::Rc::from(
            "Landroid/content/res/Configuration;.bootstrap",
        ));
        let copy_invocation = DexInvocation {
            arguments: smallvec::smallvec![bootstrap, config.clone()],
            ..invocation.clone()
        };
        let _ = self.configuration_copy_from(&copy_invocation);
        self.framework().view.borrow_mut().request_draw_traversal();
        Some(())
    }

    pub(crate) fn configuration_init_default(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &configuration_font_scale_field(),
            DexValue::Float(BOOTSTRAP_FONT_SCALE),
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &configuration_ui_mode_field(),
            DexValue::Int(self.current_configuration_ui_mode()),
        );

        Some(())
    }

    pub(crate) fn configuration_copy_from(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let receiver_key = instance_field_owner_key(&invocation.arguments[0])?;
        let source_key = instance_field_owner_key(&invocation.arguments[1])?;
        let updates = self.configuration_field_updates(&source_key);
        let mut copied_font_scale = false;
        let mut copied_ui_mode = false;

        for (field_signature, value) in updates {
            if configuration_field_name(&field_signature) == Some("fontScale") {
                copied_font_scale = true;
            }
            if configuration_field_name(&field_signature) == Some("uiMode") {
                copied_ui_mode = true;
            }

            self.update_raw_field(&receiver_key, &field_signature, value);
        }

        if !copied_font_scale {
            self.write_stored_instance_field(
                &invocation.arguments[0],
                &configuration_font_scale_field(),
                DexValue::Float(BOOTSTRAP_FONT_SCALE),
            );
        }
        if !copied_ui_mode {
            self.write_stored_instance_field(
                &invocation.arguments[0],
                &configuration_ui_mode_field(),
                DexValue::Int(self.current_configuration_ui_mode()),
            );
        }

        Some(())
    }

    pub(crate) fn write_bootstrap_configuration_fields(&self) {
        let configuration = DexValue::Reference(std::rc::Rc::from(
            "Landroid/content/res/Configuration;.bootstrap",
        ));

        self.write_stored_instance_field(
            &configuration,
            &configuration_font_scale_field(),
            DexValue::Float(BOOTSTRAP_FONT_SCALE),
        );
        self.write_stored_instance_field(
            &configuration,
            &configuration_ui_mode_field(),
            DexValue::Int(self.current_configuration_ui_mode()),
        );
        self.write_display_configuration_fields(&configuration);
    }

    fn write_display_configuration_fields(&self, configuration: &DexValue) {
        let display_size = self.display_size();
        let width = display_size.width_i32();
        let height = display_size.height_i32();
        let orientation = if width > height {
            CONFIGURATION_ORIENTATION_LANDSCAPE
        } else {
            CONFIGURATION_ORIENTATION_PORTRAIT
        };
        let screen_layout = resource_table::screen_layout_for_display(
            display_size.width() as u16,
            display_size.height() as u16,
        );

        // cite: frameworks-base ResourcesManager.java#applyDisplayMetricsToConfiguration
        for (name, value) in [
            ("touchscreen", CONFIGURATION_TOUCHSCREEN_NOTOUCH),
            ("densityDpi", BOOTSTRAP_DISPLAY_DENSITY_DPI),
            ("screenWidthDp", width),
            ("screenHeightDp", height),
            ("smallestScreenWidthDp", width.min(height)),
            ("compatScreenWidthDp", width),
            ("compatScreenHeightDp", height),
            ("compatSmallestScreenWidthDp", width.min(height)),
            ("orientation", orientation),
            ("screenLayout", screen_layout),
        ] {
            self.write_stored_instance_field(
                configuration,
                &configuration_int_field(name),
                DexValue::Int(value),
            );
        }
    }

    pub(crate) fn configuration_update_from(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let receiver_key = instance_field_owner_key(&invocation.arguments[0])?;
        let delta_key = instance_field_owner_key(&invocation.arguments[1])?;
        let updates = self.configuration_field_updates(&delta_key);
        let mut changed = 0;

        for (field_signature, value) in updates {
            if self.get_raw_field(&receiver_key, &field_signature).as_ref() == Some(&value) {
                continue;
            }

            changed |= configuration_change_mask(&field_signature);
            self.update_raw_field(&receiver_key, &field_signature, value);
        }

        Some(changed)
    }

    // cite: frameworks-base Configuration.java#equals, compareTo
    pub(crate) fn configurations_are_equal(&self, one: &DexValue, other: &DexValue) -> bool {
        let compared = |configuration: &DexValue| -> Option<BTreeMap<String, DexValue>> {
            let key = instance_field_owner_key(configuration)?;
            let mut fields = self.configuration_field_updates(&key);
            fields.retain(|(signature, value)| {
                let name = configuration_field_name(signature).unwrap_or_default();
                let is_default = match value {
                    DexValue::Float(scale) => *scale == BOOTSTRAP_FONT_SCALE,
                    value => matches!(value, DexValue::Int(0) | DexValue::Null),
                };
                !is_default && name != "seq" && !name.starts_with("compat")
            });
            Some(fields.into_iter().collect())
        };
        compared(one) == compared(other)
    }

    fn configuration_field_updates(&self, delta_key: &str) -> Vec<(String, DexValue)> {
        let Some(fields) = self.raw_fields_of_owner(delta_key) else {
            return Vec::new();
        };
        fields
            .into_iter()
            .filter(|(field_signature, _value)| configuration_field_name(field_signature).is_some())
            .collect()
    }

    pub(crate) fn resources_get_layout(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        let DexValue::Int(resource_id) = invocation.arguments[1] else {
            return None;
        };

        self.resources_get_xml_by_id(resource_id)
    }

    pub(crate) fn resources_get_xml_by_id(&self, resource_id: i32) -> Option<DexValue> {
        let parser = self.fresh_xml_resource_parser_reference(resource_id);
        let parser_key = map_identity_key(&parser);
        let parser_state = self.load_xml_parser_state(resource_id).ok()?;
        self.framework()
            .resources
            .borrow_mut()
            .xml_parsers
            .insert(parser_key, parser_state);

        Some(parser)
    }

    pub(crate) fn fresh_xml_resource_parser_reference(&self, resource_id: i32) -> DexValue {
        let parser_id = self.alloc_object_id();

        DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/content/res/XmlResourceParser;:layout/{resource_id}:parser/{parser_id}"
        )))
    }

    pub(crate) fn resources_get_dimension(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<f32>> {
        let Some(resource_id) = resources_int_resource_id(invocation) else {
            return Ok(None);
        };

        if resource_id <= 0 {
            return Err(invalid_resource_id_error("dimension", resource_id));
        }

        let value = self
            .resolve_dimension_resource_px(resource_id as u32)?
            .ok_or_else(|| resource_type_error("dimension", resource_id as u32))?;

        Ok(Some(value))
    }

    pub(crate) fn resources_get_dimension_pixel_size(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<i32>> {
        let Some(value) = self.resources_get_dimension(invocation)? else {
            return Ok(None);
        };

        Ok(Some(android_dimension_float_to_pixel_size(value)))
    }

    pub(crate) fn resources_get_dimension_pixel_offset(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<i32>> {
        let Some(value) = self.resources_get_dimension(invocation)? else {
            return Ok(None);
        };

        // cite: frameworks-base Resources.java#getDimensionPixelOffset
        // cite: frameworks-base TypedValue.java#complexToDimensionPixelOffset
        Ok(Some(value as i32))
    }

    // cite: frameworks-base Resources.java#getInteger
    pub(crate) fn resources_get_integer(&self, invocation: &DexInvocation) -> Result<Option<i32>> {
        let Some(resource_id) = resources_int_resource_id(invocation) else {
            return Ok(None);
        };

        if resource_id <= 0 {
            return Err(invalid_resource_id_error("integer", resource_id));
        }

        let value = self
            .resolve_integer_resource(resource_id as u32)?
            .ok_or_else(|| resource_type_error("integer", resource_id as u32))?;

        Ok(Some(value))
    }

    pub(crate) fn resources_get_boolean(&self, invocation: &DexInvocation) -> Result<Option<i32>> {
        let Some(resource_id) = resources_int_resource_id(invocation) else {
            return Ok(None);
        };

        if resource_id <= 0 {
            return Err(invalid_resource_id_error("boolean", resource_id));
        }

        let value = self
            .resolve_boolean_resource(resource_id as u32)?
            .ok_or_else(|| resource_type_error("boolean", resource_id as u32))?;

        Ok(Some(i32::from(value)))
    }

    pub(crate) fn resources_get_color(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexExecutionResult>> {
        let Some(resource_id) = resources_int_resource_id(invocation) else {
            return Ok(None);
        };

        if resource_id <= 0 {
            return Err(invalid_resource_id_error("color", resource_id));
        }

        let value = self
            .resolve_color_resource(resource_id as u32)?
            .ok_or_else(|| resource_type_error("color", resource_id as u32))?;

        match value {
            ResolvedColorResource::Integer(value) => {
                Ok(Some(DexExecutionResult::Int(value as i32)))
            }
            ResolvedColorResource::Complex => Ok(None),
        }
    }

    pub(crate) fn resources_get_value(&self, invocation: &DexInvocation) -> Result<Option<()>> {
        if invocation.arguments.len() != 4 {
            return Ok(None);
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return Ok(None),
        }

        let DexValue::Int(resource_id) = invocation.arguments[1] else {
            return Ok(None);
        };
        if resource_id <= 0 {
            return Err(invalid_resource_id_error("typed value", resource_id));
        }

        match &invocation.arguments[2] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return Ok(None),
        }

        let DexValue::Int(resolve_references) = invocation.arguments[3] else {
            return Ok(None);
        };

        let resource = self
            .resolve_typed_value_resource_value(resource_id as u32, resolve_references != 0)?
            .ok_or_else(|| resource_type_error("typed value", resource_id as u32))?;
        Ok(self.write_typed_value(
            &invocation.arguments[2],
            resource.resource_id as i32,
            resource.value,
        ))
    }

    #[cfg(test)]
    pub(crate) fn resolve_typed_value_resource(
        &self,
        resource_id: u32,
        resolve_references: bool,
    ) -> Result<Option<resource_table::ResourcePrimitive>> {
        let resource = self.resolve_typed_value_resource_value(resource_id, resolve_references)?;
        Ok(resource.map(|resource| resource.value))
    }

    fn resolve_typed_value_resource_value(
        &self,
        resource_id: u32,
        resolve_references: bool,
    ) -> Result<Option<ResourceValue>> {
        if resource_id == 0 {
            return Ok(Some(ResourceValue {
                resource_id,
                type_name: String::new(),
                key_name: String::new(),
                value: resource_table::ResourcePrimitive::Reference(0),
            }));
        }

        if let Some(value) = android_framework_typed_value_resource(resource_id) {
            return Ok(Some(ResourceValue {
                resource_id,
                type_name: String::new(),
                key_name: String::new(),
                value,
            }));
        }

        let Some(resource) = self.resolve_resource_value(resource_id)? else {
            return Ok(None);
        };
        // cite: frameworks-base AssetManager.java#getResourceValue
        // cite: frameworks-base AssetManager2.cpp#AssetManager2::GetResource
        if matches!(
            &resource.value,
            resource_table::ResourcePrimitive::Array(_) | resource_table::ResourcePrimitive::Bag(_)
        ) {
            return Ok(None);
        }

        if !resolve_references {
            return Ok(Some(resource));
        }

        self.resolve_resource_value_references(
            resource_id,
            Some(android_framework_typed_value_resource),
        )
    }

    fn write_typed_value(
        &self,
        out_value: &DexValue,
        resource_id: i32,
        value: resource_table::ResourcePrimitive,
    ) -> Option<()> {
        let typed_value = typed_value_from_resource_primitive(value)?;

        self.write_runtime_typed_value(out_value, resource_id, typed_value)
    }

    fn typed_array_value_from_resource_reference(
        &self,
        resource_id: u32,
    ) -> Result<Option<(u32, RuntimeTypedValue)>> {
        if resource_id == 0 {
            return Ok(None);
        }

        let resource = self.resolve_typed_array_resource_reference(resource_id)?;
        if resource.value == resource_table::ResourcePrimitive::Reference(0) {
            return Ok(None);
        }
        let resource_id = resource.resource_id;
        let value = match resource.value {
            resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_) => {
                resource_table::ResourcePrimitive::Reference(resource_id)
            }
            value => value,
        };

        Ok(typed_value_from_resource_primitive(value).map(|value| (resource_id, value)))
    }

    fn typed_value_from_resource_reference(
        &self,
        resource_id: u32,
    ) -> Result<Option<(u32, RuntimeTypedValue)>> {
        if resource_id == 0 {
            return Ok(typed_value_from_resource_primitive(
                resource_table::ResourcePrimitive::Reference(0),
            )
            .map(|value| (0, value)));
        }

        let resource = self.resolve_typed_array_resource_reference(resource_id)?;
        let resource_id = resource.resource_id;

        Ok(typed_value_from_resource_primitive(resource.value).map(|value| (resource_id, value)))
    }

    fn write_runtime_typed_value(
        &self,
        out_value: &DexValue,
        resource_id: i32,
        typed_value: RuntimeTypedValue,
    ) -> Option<()> {
        self.write_stored_instance_field(
            out_value,
            &typed_value_int_field("type"),
            DexValue::Int(typed_value.value_type),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            out_value,
            &typed_value_int_field("data"),
            DexValue::Int(typed_value.data),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            out_value,
            &typed_value_char_sequence_field("string"),
            typed_value.string.unwrap_or(DexValue::Null),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            out_value,
            &typed_value_int_field("assetCookie"),
            DexValue::Int(0),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            out_value,
            &typed_value_int_field("resourceId"),
            DexValue::Int(resource_id),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            out_value,
            &typed_value_int_field("changingConfigurations"),
            DexValue::Int(0),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            out_value,
            &typed_value_int_field("density"),
            DexValue::Int(0),
        )
        .then_some(())?;

        Some(())
    }

    pub(crate) fn typed_array_get_text(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexValue>> {
        let Some(index) = typed_array_index(invocation) else {
            return Ok(None);
        };
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            let value = self.typed_array_resource_primitive_text(value)?;
            return Ok(Some(
                value
                    .map(|value| DexValue::String(value.into()))
                    .unwrap_or(DexValue::Null),
            ));
        }

        let value = match self.typed_array_xml_attribute_value(&invocation.arguments[0], index) {
            Some(binary_xml::XmlValue::Reference(0) | binary_xml::XmlValue::Null) => None,
            Some(binary_xml::XmlValue::Reference(resource_id)) => {
                let resource = self.resolve_typed_array_resource_reference(resource_id)?;
                self.typed_array_resource_primitive_text(resource.value)?
            }
            Some(value) => self.xml_value_text(&value)?,
            None => None,
        };

        Ok(Some(
            value
                .map(|value| DexValue::String(value.into()))
                .unwrap_or(DexValue::Null),
        ))
    }

    pub(crate) fn typed_array_get_text_array(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexValue>> {
        let Some(index) = typed_array_index(invocation) else {
            return Ok(None);
        };
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return self.typed_array_text_array_from_primitive(value);
        }
        let Some(value) = self.typed_array_xml_attribute_value(&invocation.arguments[0], index)
        else {
            return Ok(Some(DexValue::Null));
        };
        match value {
            binary_xml::XmlValue::Null | binary_xml::XmlValue::Reference(0) => {
                Ok(Some(DexValue::Null))
            }
            binary_xml::XmlValue::Reference(resource_id) => self
                .typed_array_text_array_from_primitive(
                    resource_table::ResourcePrimitive::Reference(resource_id),
                ),
            _ => self.typed_array_text_array_from_resource_id(0),
        }
    }

    pub(crate) fn typed_array_get_drawable(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let index = typed_array_index(invocation)?;
        let value = self
            .typed_array_xml_attribute_value(&invocation.arguments[0], index)
            .and_then(|value| self.xml_value_drawable(&value));

        Some(value.unwrap_or(DexValue::Null))
    }

    pub(crate) fn typed_array_get_resource_id(&self, invocation: &DexInvocation) -> Option<i32> {
        let (index, default_value) = typed_array_index_and_default_int(invocation)?;
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            if value == resource_table::ResourcePrimitive::Reference(0) {
                return Some(default_value);
            }
            return Some(resource_primitive_resource_id(&value).unwrap_or(default_value));
        }

        let value = self
            .typed_array_xml_attribute_value(&invocation.arguments[0], index)
            .and_then(|value| xml_value_resource_id(&value));

        Some(value.unwrap_or(default_value))
    }

    pub(crate) fn typed_array_get_float(&self, invocation: &DexInvocation) -> Option<f32> {
        let (index, default_value) = typed_array_index_and_default_float(invocation)?;
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return Some(resource_primitive_float(&value).unwrap_or(default_value));
        }

        let value = self
            .typed_array_xml_attribute_value(&invocation.arguments[0], index)
            .and_then(|value| xml_value_float(&value));

        Some(value.unwrap_or(default_value))
    }

    pub(crate) fn typed_array_get_dimension(&self, invocation: &DexInvocation) -> Option<f32> {
        let (index, default_value) = typed_array_index_and_default_float(invocation)?;
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return Some(resource_primitive_float(&value).unwrap_or(default_value));
        }

        let value = self
            .typed_array_xml_attribute_value(&invocation.arguments[0], index)
            .and_then(|value| xml_value_float(&value));

        Some(value.unwrap_or(default_value))
    }

    // cite: frameworks-base TypedArray.java#getDimensionPixelOffset
    // cite: frameworks-base AttributeResolution.cpp#ResolveAttrs, ApplyStyle
    pub(crate) fn typed_array_get_dimension_pixel_offset(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<i32, &'static str>> {
        self.typed_array_get_dimension_px(invocation, android_complex_dimension_to_pixel_offset)
    }

    // cite: frameworks-base TypedArray.java#getDimensionPixelSize
    // cite: frameworks-base AttributeResolution.cpp#ResolveAttrs, ApplyStyle
    pub(crate) fn typed_array_get_dimension_pixel_size(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<i32, &'static str>> {
        self.typed_array_get_dimension_px(invocation, android_complex_dimension_to_pixel_size)
    }

    fn typed_array_get_dimension_px(
        &self,
        invocation: &DexInvocation,
        to_px: fn(u32) -> i32,
    ) -> Option<std::result::Result<i32, &'static str>> {
        let (index, default_value) = typed_array_index_and_default_int(invocation)?;
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return Some(self.resolve_primitive_dimension_px(value, default_value, to_px));
        }

        let Some(value) = self.typed_array_xml_attribute_value(&invocation.arguments[0], index)
        else {
            return Some(Ok(default_value));
        };
        match value {
            binary_xml::XmlValue::Null | binary_xml::XmlValue::Reference(0) => {
                Some(Ok(default_value))
            }
            binary_xml::XmlValue::Dimension(value) => Some(Ok(to_px(value))),
            binary_xml::XmlValue::Reference(resource_id) => {
                Some(self.resolve_primitive_dimension_px(
                    resource_table::ResourcePrimitive::Reference(resource_id),
                    default_value,
                    to_px,
                ))
            }
            binary_xml::XmlValue::AttributeReference(attribute_id) => {
                Some(self.resolve_primitive_dimension_px(
                    resource_table::ResourcePrimitive::Attribute(attribute_id),
                    default_value,
                    to_px,
                ))
            }
            _ => Some(Err("Ljava/lang/UnsupportedOperationException;")),
        }
    }

    fn resolve_primitive_dimension_px(
        &self,
        initial: resource_table::ResourcePrimitive,
        default_value: i32,
        to_px: fn(u32) -> i32,
    ) -> std::result::Result<i32, &'static str> {
        let mut current = initial;
        for _ in 0..20 {
            match current {
                resource_table::ResourcePrimitive::Reference(0) => return Ok(default_value),
                resource_table::ResourcePrimitive::Dimension(raw) => {
                    return Ok(to_px(raw));
                }
                resource_table::ResourcePrimitive::Reference(resource_id) => {
                    match self
                        .resolve_resource_primitive_references(resource_id, None)
                        .ok()
                        .flatten()
                    {
                        Some(next) => current = next,
                        None => return Ok(default_value),
                    }
                }
                resource_table::ResourcePrimitive::Attribute(attribute_id) => {
                    let theme_ref = self
                        .active_activity_receiver()
                        .and_then(|activity| self.ensure_context_theme(&activity));
                    match theme_ref
                        .as_ref()
                        .and_then(|theme| self.resolve_theme_attribute(theme, attribute_id))
                    {
                        Some(next) => current = next,
                        None => {
                            return Ok(crate::android_framework::framework_attr_dimension_px(
                                attribute_id,
                            )
                            .unwrap_or(default_value));
                        }
                    }
                }
                _ => return Err("Ljava/lang/UnsupportedOperationException;"),
            }
        }
        Err("Ljava/lang/UnsupportedOperationException;")
    }

    // cite: frameworks-base TypedArray.java#getLayoutDimension
    pub(crate) fn typed_array_get_layout_dimension(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        let (index, default_value) = typed_array_index_and_default_int(invocation)?;
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return Some(match value {
                resource_table::ResourcePrimitive::Dimension(value) => {
                    android_complex_dimension_to_pixel_size(value)
                }
                value => resource_primitive_raw_int(&value).unwrap_or(default_value),
            });
        }

        let Some(value) = self.typed_array_xml_attribute_value(&invocation.arguments[0], index)
        else {
            return Some(default_value);
        };

        Some(match value {
            binary_xml::XmlValue::Dimension(value) => {
                android_complex_dimension_to_pixel_size(value)
            }
            value => xml_value_raw_int(&value).unwrap_or(default_value),
        })
    }

    pub(crate) fn typed_array_get_value(&self, invocation: &DexInvocation) -> Result<Option<i32>> {
        let Some((index, out_value)) = typed_array_get_value_arguments(invocation) else {
            return Ok(None);
        };
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            // cite: frameworks-base AttributeResolution.cpp#ResolveAttrs, ApplyStyle
            // cite: frameworks-base TypedArray.java#getValue, getValueAt
            if value == resource_table::ResourcePrimitive::Reference(0) {
                return Ok(Some(0));
            }
            let (resource_id, value) = match value {
                resource_table::ResourcePrimitive::Reference(resource_id) => {
                    let resource = self.resolve_typed_array_resource_reference(resource_id)?;
                    if resource.value == resource_table::ResourcePrimitive::Reference(0) {
                        return Ok(Some(0));
                    }
                    let resource_id = resource.resource_id;
                    let value = match resource.value {
                        resource_table::ResourcePrimitive::Array(_)
                        | resource_table::ResourcePrimitive::Bag(_) => {
                            resource_table::ResourcePrimitive::Reference(resource_id)
                        }
                        value => value,
                    };
                    (resource_id as i32, value)
                }
                value => (0, value),
            };
            let Some(()) = self.write_typed_value(out_value, resource_id, value) else {
                return Ok(None);
            };
            return Ok(Some(1));
        }

        let Some(value) = self.typed_array_xml_attribute_value(&invocation.arguments[0], index)
        else {
            return Ok(Some(0));
        };
        if matches!(
            &value,
            binary_xml::XmlValue::Null | binary_xml::XmlValue::Reference(0)
        ) {
            return Ok(Some(0));
        }

        let Some((resource_id, typed_value)) = self.typed_value_from_xml_attribute_value(value)?
        else {
            return Ok(Some(0));
        };
        let Some(()) = self.write_runtime_typed_value(out_value, resource_id, typed_value) else {
            return Ok(None);
        };

        Ok(Some(1))
    }

    pub(crate) fn typed_array_has_value(&self, invocation: &DexInvocation) -> Option<i32> {
        let index = typed_array_index(invocation)?;
        let typed_array_key = map_identity_key(&invocation.arguments[0]);
        if let Some(typed_array) = self
            .framework()
            .resources
            .borrow()
            .typed_arrays
            .get(&typed_array_key)
        {
            // cite: frameworks-base AttributeResolution.cpp#ResolveAttrs, ApplyStyle
            // cite: frameworks-base TypedArray.java#hasValue
            if let Some(value) = typed_array.values.get(&index) {
                return Some(i32::from(
                    value != &resource_table::ResourcePrimitive::Reference(0),
                ));
            }
        }

        let value = self.typed_array_xml_attribute_value(&invocation.arguments[0], index);
        Some(i32::from(!matches!(
            value,
            None | Some(binary_xml::XmlValue::Null) | Some(binary_xml::XmlValue::Reference(0))
        )))
    }

    // cite: frameworks-base TypedArray.java#getBoolean
    // cite: frameworks-base XmlUtils.java#convertValueToBoolean
    pub(crate) fn typed_array_get_boolean(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<i32>> {
        let Some((index, default_value)) = typed_array_index_and_default_int(invocation) else {
            return Ok(None);
        };
        let typed_array = &invocation.arguments[0];
        let value = match self.typed_array_resolved_value(typed_array, index) {
            Some(resource_table::ResourcePrimitive::Reference(resource_id)) => self
                .typed_array_value_from_resource_reference(resource_id)?
                .map(|(_, value)| value),
            Some(value) => typed_value_from_resource_primitive(value),
            None => match self.typed_array_xml_attribute_value(typed_array, index) {
                Some(value) => self
                    .typed_value_from_xml_attribute_value(value)?
                    .map(|(_, value)| value),
                None => None,
            },
        };
        let result = match value {
            None => default_value,
            Some(RuntimeTypedValue {
                value_type: 0x10..=0x1f,
                data,
                ..
            }) => data,
            Some(RuntimeTypedValue {
                string: Some(DexValue::String(text)),
                ..
            }) => match &*text {
                "" => default_value,
                text => i32::from(matches!(text, "1" | "true" | "TRUE")),
            },
            Some(_) => 0,
        };
        Ok(Some(i32::from(result != 0)))
    }

    // cite: frameworks-base TypedArray.java#getInt
    // cite: frameworks-base XmlUtils.java#convertValueToInt
    pub(crate) fn typed_array_get_int(&self, invocation: &DexInvocation) -> Option<i32> {
        let (index, default_value) = typed_array_index_and_default_int(invocation)?;
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return Some(resource_primitive_int(&value).unwrap_or(default_value));
        }

        let Some(value) = self.typed_array_xml_attribute_value(&invocation.arguments[0], index)
        else {
            return Some(default_value);
        };

        match &value {
            binary_xml::XmlValue::Null | binary_xml::XmlValue::Reference(0) => Some(default_value),
            binary_xml::XmlValue::String(value) if value.is_empty() => Some(default_value),
            _ => xml_value_int(&value),
        }
    }

    // cite: frameworks-base TypedArray.java#getColor
    pub(crate) fn typed_array_get_color(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexExecutionResult>> {
        let Some((index, default_value)) = typed_array_index_and_default_int(invocation) else {
            return Ok(None);
        };
        if let Some(value) = self.typed_array_resolved_value(&invocation.arguments[0], index) {
            return self.typed_array_color_from_primitive(value, index, default_value);
        }

        let Some(value) = self.typed_array_xml_attribute_value(&invocation.arguments[0], index)
        else {
            return Ok(Some(DexExecutionResult::Int(default_value)));
        };

        let result = match value {
            binary_xml::XmlValue::Color(value) | binary_xml::XmlValue::Hex(value) => {
                DexExecutionResult::Int(value as i32)
            }
            binary_xml::XmlValue::Integer(value) => DexExecutionResult::Int(value),
            binary_xml::XmlValue::Boolean(value) => {
                DexExecutionResult::Int(if value { -1 } else { 0 })
            }
            binary_xml::XmlValue::Unknown {
                data_type, data, ..
            } if (0x10..=0x1f).contains(&data_type) => DexExecutionResult::Int(data as i32),
            binary_xml::XmlValue::Reference(0) | binary_xml::XmlValue::Null => {
                DexExecutionResult::Int(default_value)
            }
            binary_xml::XmlValue::Reference(resource_id) => {
                return self.typed_array_color_from_primitive(
                    resource_table::ResourcePrimitive::Reference(resource_id),
                    index,
                    default_value,
                );
            }
            binary_xml::XmlValue::String(_) => return Ok(None),
            binary_xml::XmlValue::AttributeReference(_) => {
                self.typed_array_unsupported_color(index, TYPED_VALUE_TYPE_ATTRIBUTE)
            }
            binary_xml::XmlValue::Float(_) => {
                self.typed_array_unsupported_color(index, TYPED_VALUE_TYPE_FLOAT)
            }
            binary_xml::XmlValue::Dimension(_) => {
                self.typed_array_unsupported_color(index, TYPED_VALUE_TYPE_DIMENSION)
            }
            binary_xml::XmlValue::Fraction(_) => {
                self.typed_array_unsupported_color(index, TYPED_VALUE_TYPE_FRACTION)
            }
            binary_xml::XmlValue::Unknown { data_type, .. } => {
                self.typed_array_unsupported_color(index, i32::from(data_type))
            }
        };
        Ok(Some(result))
    }

    fn typed_array_color_from_primitive(
        &self,
        value: resource_table::ResourcePrimitive,
        index: i32,
        default_value: i32,
    ) -> Result<Option<DexExecutionResult>> {
        let value = match value {
            resource_table::ResourcePrimitive::Reference(0) => {
                return Ok(Some(DexExecutionResult::Int(default_value)));
            }
            resource_table::ResourcePrimitive::Reference(resource_id) => {
                self.resolve_typed_array_resource_reference(resource_id)?
                    .value
            }
            value => value,
        };
        if let Some(data) = resource_primitive_integer_family_data(&value) {
            return Ok(Some(DexExecutionResult::Int(data as i32)));
        }
        let result = match value {
            resource_table::ResourcePrimitive::Reference(0) => {
                DexExecutionResult::Int(default_value)
            }
            resource_table::ResourcePrimitive::Integer(_)
            | resource_table::ResourcePrimitive::Hex(_)
            | resource_table::ResourcePrimitive::Boolean(_)
            | resource_table::ResourcePrimitive::Color(_) => unreachable!(),
            // cite: frameworks-base TypedArray.java#getColor
            resource_table::ResourcePrimitive::String(path) if path.ends_with(".xml") => {
                if let Some(csl) = self.inflate_color_state_list_xml(&path, None, 0)? {
                    let color = match self
                        .read_stored_instance_field(&csl, &color_state_list_default_color_field())
                    {
                        Some(DexValue::Int(color)) => color,
                        _ => default_value,
                    };
                    return Ok(Some(DexExecutionResult::Int(color)));
                }
                return Ok(None);
            }
            resource_table::ResourcePrimitive::String(_) => return Ok(None),
            value @ (resource_table::ResourcePrimitive::Reference(_)
            | resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Dimension(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. }) => {
                let value_type = typed_value_from_resource_primitive(value)
                    .map_or(TYPED_VALUE_TYPE_REFERENCE, |value| value.value_type);
                self.typed_array_unsupported_color(index, value_type)
            }
        };

        Ok(Some(result))
    }

    fn typed_array_unsupported_color(&self, index: i32, value_type: i32) -> DexExecutionResult {
        // cite: frameworks-base TypedArray.java#getColor
        DexExecutionResult::Throw(self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Ljava/lang/UnsupportedOperationException;".to_owned(),
            detail_message: Some(format!(
                "Can't convert value at index {index} to color: type=0x{value_type:x}"
            )),
        }))
    }

    pub(crate) fn typed_array_get_color_state_list(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexExecutionResult>> {
        let Some(index) = typed_array_index(invocation) else {
            return Ok(None);
        };
        let value = match self.typed_array_resolved_value(&invocation.arguments[0], index) {
            Some(value) => value,
            None => match self.typed_array_xml_attribute_value(&invocation.arguments[0], index) {
                None
                | Some(binary_xml::XmlValue::Null)
                | Some(binary_xml::XmlValue::Reference(0)) => {
                    return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
                }
                Some(binary_xml::XmlValue::Reference(resource_id)) => {
                    resource_table::ResourcePrimitive::Reference(resource_id)
                }
                Some(binary_xml::XmlValue::Color(value)) => {
                    resource_table::ResourcePrimitive::Color(value)
                }
                Some(binary_xml::XmlValue::Hex(value)) => {
                    resource_table::ResourcePrimitive::Hex(value)
                }
                Some(binary_xml::XmlValue::Integer(value)) => {
                    resource_table::ResourcePrimitive::Integer(value)
                }
                Some(binary_xml::XmlValue::Boolean(value)) => {
                    resource_table::ResourcePrimitive::Boolean(value)
                }
                Some(binary_xml::XmlValue::String(value)) => {
                    resource_table::ResourcePrimitive::String(value)
                }
                Some(binary_xml::XmlValue::AttributeReference(value)) => {
                    resource_table::ResourcePrimitive::Attribute(value)
                }
                Some(binary_xml::XmlValue::Float(value)) => {
                    resource_table::ResourcePrimitive::Float(value)
                }
                Some(binary_xml::XmlValue::Dimension(value)) => {
                    resource_table::ResourcePrimitive::Dimension(value)
                }
                Some(binary_xml::XmlValue::Fraction(value)) => {
                    resource_table::ResourcePrimitive::Fraction(value)
                }
                Some(binary_xml::XmlValue::Unknown {
                    data_type, data, ..
                }) => resource_table::ResourcePrimitive::Unknown { data_type, data },
            },
        };
        let value = match value {
            resource_table::ResourcePrimitive::Reference(0) => {
                return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
            }
            resource_table::ResourcePrimitive::Reference(resource_id) => {
                self.resolve_typed_array_resource_reference(resource_id)?
                    .value
            }
            value => value,
        };
        let color = match value {
            resource_table::ResourcePrimitive::Color(value) => value as i32,
            resource_table::ResourcePrimitive::String(path) if path.ends_with(".xml") => {
                if let Some(csl) = self.inflate_color_state_list_xml(&path, None, 0)? {
                    return Ok(Some(DexExecutionResult::Value(csl)));
                }
                return Ok(None);
            }
            resource_table::ResourcePrimitive::String(_) => return Ok(None),
            resource_table::ResourcePrimitive::Reference(0) => {
                return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
            }
            value => {
                let value_type = typed_value_from_resource_primitive(value)
                    .map_or(TYPED_VALUE_TYPE_REFERENCE, |value| value.value_type);
                // cite: frameworks-base TypedArray.java#getColorStateList
                // cite: frameworks-base ResourcesImpl.java#loadColorStateList, loadComplexColorFromName
                return Ok(Some(DexExecutionResult::Throw(
                    self.allocate_generated_exception(DexGeneratedException {
                        class_descriptor: "Ljava/lang/UnsupportedOperationException;".to_owned(),
                        detail_message: Some(format!(
                            "Can't convert value at index {index} to ColorStateList: type=0x{value_type:x}"
                        )),
                    }),
                )));
            }
        };
        let invocation = DexInvocation {
            arguments: smallvec::smallvec![DexValue::Int(color)],
            ..invocation.clone()
        };

        Ok(self
            .color_state_list_value_of(&invocation)
            .map(DexExecutionResult::Value))
    }

    fn typed_array_resolved_value(
        &self,
        typed_array: &DexValue,
        index: i32,
    ) -> Option<resource_table::ResourcePrimitive> {
        let typed_array_key = map_identity_key(typed_array);
        self.framework()
            .resources
            .borrow()
            .typed_arrays
            .get(&typed_array_key)?
            .values
            .get(&index)
            .cloned()
    }

    fn typed_value_from_xml_attribute_value(
        &self,
        value: binary_xml::XmlValue,
    ) -> Result<Option<(i32, RuntimeTypedValue)>> {
        let resource_id = xml_typed_value_resource_id(&value);

        if let binary_xml::XmlValue::Reference(reference_id) = value {
            let Some((resource_id, typed_value)) =
                self.typed_array_value_from_resource_reference(reference_id)?
            else {
                return Ok(None);
            };
            return Ok(Some((resource_id as i32, typed_value)));
        }

        Ok(typed_value_from_xml_value(value).map(|value| (resource_id, value)))
    }

    pub(crate) fn typed_array_xml_attribute_value(
        &self,
        typed_array: &DexValue,
        index: i32,
    ) -> Option<binary_xml::XmlValue> {
        let index = usize::try_from(index).ok()?;
        let typed_array_key = map_identity_key(typed_array);
        let resources = self.framework().resources.borrow();
        let parser = resources
            .xml_parsers
            .iter()
            .find(|(key, _)| typed_array_reference_contains_key(&typed_array_key, key))
            .map(|(_, parser)| parser)?;
        let XmlParserPosition::Event(event_index) = parser.position else {
            return None;
        };
        let XmlEvent::Start(element) = parser.events.get(event_index)? else {
            return None;
        };
        let styleable_entry = self.array_find_matching_key_value(
            &|key| typed_array_reference_contains_key(&typed_array_key, key),
            index,
        )?;
        let attribute_name = self.styleable_attribute_name(&styleable_entry)?;
        let attribute_resource_id = Self::styleable_attribute_resource_id(&styleable_entry);
        // cite: frameworks-base AttributeResolution.cpp#XmlAttributeFinder
        // cite: frameworks-base ResourceTypes.cpp#getAttributeNameResID
        let attribute = match attribute_resource_id {
            Some(resource_id) if resource_id >> 24 == 0x01 => {
                element.attributes.iter().find(|attribute| {
                    attribute.name == attribute_name
                        && attribute.namespace.as_deref() == Some(ANDROID_RESOURCE_NAMESPACE)
                })
            }
            Some(_) => element.attributes.iter().find(|attribute| {
                attribute.name == attribute_name
                    && attribute.namespace.as_deref() != Some(ANDROID_RESOURCE_NAMESPACE)
            }),
            None => element.attribute(&attribute_name),
        }?;

        Some(attribute.value.clone())
    }

    pub(crate) fn styleable_attribute_name(&self, value: &DexValue) -> Option<String> {
        match value {
            DexValue::Int(resource_id) if *resource_id > 0 => {
                self.resource_key_name(*resource_id as u32)
            }
            DexValue::String(name) => Some(name.clone().to_string()),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => None,
        }
    }

    fn styleable_attribute_resource_id(value: &DexValue) -> Option<u32> {
        match value {
            DexValue::Int(resource_id) if *resource_id > 0 => Some(*resource_id as u32),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_)
            | DexValue::Object(_)
            | DexValue::Reference(_) => None,
        }
    }

    pub(crate) fn resource_key_name(&self, resource_id: u32) -> Option<String> {
        if let Some(name) = android_framework_attr_name(resource_id) {
            return Some(name.to_owned());
        }

        self.resolve_resource_value(resource_id)
            .ok()
            .flatten()
            .map(|resource| resource.key_name)
    }

    pub(crate) fn resource_type_and_key_name(&self, resource_id: u32) -> Option<(String, String)> {
        self.resolve_resource_value(resource_id)
            .ok()
            .flatten()
            .map(|resource| (resource.type_name, resource.key_name))
    }

    pub(crate) fn xml_value_text(&self, value: &binary_xml::XmlValue) -> Result<Option<String>> {
        match value {
            binary_xml::XmlValue::String(value) => Ok(Some(value.clone())),
            binary_xml::XmlValue::Reference(resource_id) => {
                self.resolve_string_resource_text(*resource_id)
            }
            binary_xml::XmlValue::Boolean(value) => Ok(Some(value.to_string())),
            binary_xml::XmlValue::Integer(value) => Ok(Some(value.to_string())),
            binary_xml::XmlValue::Hex(value) => Ok(Some(format!("0x{value:08x}"))),
            binary_xml::XmlValue::Null
            | binary_xml::XmlValue::AttributeReference(_)
            | binary_xml::XmlValue::Float(_)
            | binary_xml::XmlValue::Dimension(_)
            | binary_xml::XmlValue::Fraction(_)
            | binary_xml::XmlValue::Color(_)
            | binary_xml::XmlValue::Unknown { .. } => Ok(None),
        }
    }

    pub(crate) fn xml_value_drawable(&self, value: &binary_xml::XmlValue) -> Option<DexValue> {
        match value {
            binary_xml::XmlValue::Reference(resource_id) if *resource_id != 0 => {
                Some(self.drawable_resource_value(*resource_id))
            }
            binary_xml::XmlValue::Null
            | binary_xml::XmlValue::Integer(0)
            | binary_xml::XmlValue::Hex(0) => Some(DexValue::Null),
            binary_xml::XmlValue::String(_)
            | binary_xml::XmlValue::Boolean(_)
            | binary_xml::XmlValue::Integer(_)
            | binary_xml::XmlValue::Hex(_)
            | binary_xml::XmlValue::Reference(_)
            | binary_xml::XmlValue::AttributeReference(_)
            | binary_xml::XmlValue::Float(_)
            | binary_xml::XmlValue::Dimension(_)
            | binary_xml::XmlValue::Fraction(_)
            | binary_xml::XmlValue::Color(_)
            | binary_xml::XmlValue::Unknown { .. } => None,
        }
    }

    pub(crate) fn resolve_string_resource_text(&self, resource_id: u32) -> Result<Option<String>> {
        if let Some(text) = android_framework::string_resource(resource_id) {
            return Ok(Some(text.to_owned()));
        }
        let Some(value) = self.resolve_resource_primitive_references(resource_id, None)? else {
            return Ok(None);
        };

        match value {
            resource_table::ResourcePrimitive::Reference(next_resource_id) => {
                Ok(Some(format!("@{next_resource_id}")))
            }
            resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_) => Ok(None),
            value => Ok(resource_primitive_coerce_to_string(&value)),
        }
    }

    pub(crate) fn resolve_text_array_resource(
        &self,
        resource_id: u32,
    ) -> Result<Option<Vec<Option<String>>>> {
        let Some(value) = self.resolve_array_resource_value_references(resource_id)? else {
            return Ok(None);
        };
        let value = value.value;

        match value {
            resource_table::ResourcePrimitive::Array(values) => {
                let mut strings = Vec::with_capacity(values.len());
                for value in values {
                    strings.push(self.resource_primitive_text(value)?);
                }
                Ok(Some(strings))
            }
            resource_table::ResourcePrimitive::Reference(0) => Ok(None),
            resource_table::ResourcePrimitive::Reference(next_resource_id) => Err(
                unresolved_terminal_reference_error(resource_id, next_resource_id),
            ),
            resource_table::ResourcePrimitive::String(_)
            | resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Dimension(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Integer(_)
            | resource_table::ResourcePrimitive::Hex(_)
            | resource_table::ResourcePrimitive::Boolean(_)
            | resource_table::ResourcePrimitive::Color(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. } => Ok(None),
        }
    }

    // cite: frameworks-base AssetManager.java#getResourceBagText
    // cite: frameworks-base ResourcesImpl.java#getQuantityText
    pub(crate) fn resolve_quantity_text(
        &self,
        resource_id: u32,
        quantity: i32,
    ) -> Result<Option<String>> {
        let Some(resource) = self.resolve_array_resource_value_references(resource_id)? else {
            return Ok(None);
        };
        let resource_table::ResourcePrimitive::Bag(bag) = resource.value else {
            return Ok(None);
        };
        match quantity_value(&bag, quantity) {
            Some(value) => self.resource_primitive_text(value.clone()),
            None => Ok(None),
        }
    }

    fn resource_primitive_text(
        &self,
        value: resource_table::ResourcePrimitive,
    ) -> Result<Option<String>> {
        match value {
            resource_table::ResourcePrimitive::Reference(0) => Ok(None),
            resource_table::ResourcePrimitive::Reference(resource_id) => {
                let Some(resource) = self.resolve_resource_value_references(resource_id, None)?
                else {
                    return Ok(None);
                };
                match resource.value {
                    resource_table::ResourcePrimitive::String(value) => Ok(Some(value)),
                    _ => Ok(None),
                }
            }
            resource_table::ResourcePrimitive::String(value) => Ok(Some(value)),
            resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Dimension(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Integer(_)
            | resource_table::ResourcePrimitive::Hex(_)
            | resource_table::ResourcePrimitive::Boolean(_)
            | resource_table::ResourcePrimitive::Color(_)
            | resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. } => Ok(None),
        }
    }

    pub(crate) fn typed_array_resource_primitive_text(
        &self,
        value: resource_table::ResourcePrimitive,
    ) -> Result<Option<String>> {
        let value = match value {
            resource_table::ResourcePrimitive::Reference(0) => return Ok(None),
            resource_table::ResourcePrimitive::Reference(resource_id) => {
                let resource = self.resolve_typed_array_resource_reference(resource_id)?;
                if resource.value == resource_table::ResourcePrimitive::Reference(0) {
                    return Ok(None);
                }
                resource.value
            }
            value => value,
        };

        Ok(resource_primitive_coerce_to_string(&value))
    }

    fn typed_array_text_array_from_primitive(
        &self,
        value: resource_table::ResourcePrimitive,
    ) -> Result<Option<DexValue>> {
        let resource_id = match value {
            resource_table::ResourcePrimitive::Reference(0) => {
                return Ok(Some(DexValue::Null));
            }
            resource_table::ResourcePrimitive::Reference(resource_id) => {
                let resource = self.resolve_typed_array_resource_reference(resource_id)?;
                if resource.value == resource_table::ResourcePrimitive::Reference(0) {
                    return Ok(Some(DexValue::Null));
                }
                resource.resource_id
            }
            _ => 0,
        };

        self.typed_array_text_array_from_resource_id(resource_id)
    }

    fn typed_array_text_array_from_resource_id(
        &self,
        resource_id: u32,
    ) -> Result<Option<DexValue>> {
        // cite: frameworks-base TypedArray.java#getTextArray
        let values = self
            .resolve_text_array_resource(resource_id)?
            .ok_or_else(|| resource_type_error("text array", resource_id))?;
        let values = values
            .into_iter()
            .map(|value| {
                value
                    .map(|value| DexValue::String(value.into()))
                    .unwrap_or(DexValue::Null)
            })
            .collect();

        Ok(Some(self.allocate_filled_array(
            "[Ljava/lang/CharSequence;".to_owned(),
            values,
        )))
    }

    // cite: frameworks-base Resources.java#getInteger
    pub(crate) fn resolve_integer_resource(&self, resource_id: u32) -> Result<Option<i32>> {
        if let Some(value) = crate::android_framework::framework_integer_resource(resource_id) {
            return Ok(Some(value));
        }
        let Some(value) = self.resolve_resource_primitive_references(resource_id, None)? else {
            return Ok(None);
        };

        match value {
            resource_table::ResourcePrimitive::Integer(value) => Ok(Some(value)),
            resource_table::ResourcePrimitive::Hex(value) => Ok(Some(value as i32)),
            resource_table::ResourcePrimitive::Color(value) => Ok(Some(value as i32)),
            resource_table::ResourcePrimitive::Boolean(value) => Ok(Some(i32::from(value))),
            resource_table::ResourcePrimitive::Unknown { data_type, data }
                if (0x10..=0x1f).contains(&data_type) =>
            {
                Ok(Some(data as i32))
            }
            resource_table::ResourcePrimitive::Reference(0) => Ok(None),
            resource_table::ResourcePrimitive::Reference(next_resource_id) => Err(
                unresolved_terminal_reference_error(resource_id, next_resource_id),
            ),
            resource_table::ResourcePrimitive::String(_)
            | resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Dimension(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. } => Ok(None),
        }
    }

    pub(crate) fn resolve_boolean_resource(&self, resource_id: u32) -> Result<Option<bool>> {
        let Some(value) = self.resolve_resource_primitive_references(resource_id, None)? else {
            return Ok(None);
        };

        match value {
            resource_table::ResourcePrimitive::Boolean(value) => Ok(Some(value)),
            resource_table::ResourcePrimitive::Integer(value) => Ok(Some(value != 0)),
            resource_table::ResourcePrimitive::Hex(value) => Ok(Some(value != 0)),
            resource_table::ResourcePrimitive::Color(value) => Ok(Some(value != 0)),
            resource_table::ResourcePrimitive::Unknown { data_type, data }
                if (0x10..=0x1f).contains(&data_type) =>
            {
                Ok(Some(data != 0))
            }
            resource_table::ResourcePrimitive::Reference(0) => Ok(None),
            resource_table::ResourcePrimitive::Reference(next_resource_id) => Err(
                unresolved_terminal_reference_error(resource_id, next_resource_id),
            ),
            resource_table::ResourcePrimitive::String(_)
            | resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Dimension(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. } => Ok(None),
        }
    }

    // cite: frameworks-base Resources.java#getColorStateList
    // cite: frameworks-base ColorStateList.java#inflate
    pub(crate) fn resources_get_color_state_list(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexExecutionResult>> {
        if !matches!(invocation.arguments.len(), 2 | 3) {
            return Ok(None);
        }
        let DexValue::Int(resource_id) = invocation.arguments[1] else {
            return Ok(None);
        };
        let theme_context = invocation
            .arguments
            .get(2)
            .filter(|t| !matches!(t, DexValue::Null));
        let resource_id = resource_id as u32;
        if let Some(value) = self.resolve_resource_primitive_references(
            resource_id,
            Some(android_framework_color_resource),
        )? {
            if let resource_table::ResourcePrimitive::String(path) = value {
                if path.ends_with(".xml") {
                    if let Some(csl) = self.inflate_color_state_list_xml(&path, theme_context, 0)? {
                        return Ok(Some(DexExecutionResult::Value(csl)));
                    }
                }
            }
        }
        let color = match self.resources_get_color(invocation)? {
            Some(DexExecutionResult::Int(color)) => color,
            Some(other) => return Ok(Some(other)),
            None => return Ok(None),
        };
        let csl_invocation = DexInvocation {
            arguments: smallvec::smallvec![DexValue::Int(color)],
            ..invocation.clone()
        };
        Ok(self
            .color_state_list_value_of(&csl_invocation)
            .map(DexExecutionResult::Value))
    }

    pub(crate) fn state_attribute_id(&self, name: &str) -> Option<u32> {
        android_state_attr_resource_id(name).or_else(|| {
            let id = self.resource_identifier(name, "attr", self.package_name()?);
            (id > 0).then_some(id as u32)
        })
    }

    // cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
    fn parse_color_state_list_xml_entries(
        &self,
        path: &str,
        theme_context: Option<&DexValue>,
        depth: usize,
    ) -> Result<Option<Vec<(Vec<i32>, i32)>>> {
        if depth >= 8 {
            return Ok(None);
        }
        let Some(apk) = self.cached_apk() else {
            return Ok(None);
        };
        let Ok(events) = apk.read_xml_events(path) else {
            return Ok(None);
        };
        let mut in_selector = false;
        let mut entries: Vec<(Vec<i32>, i32)> = Vec::new();
        for event in events.iter() {
            match event {
                crate::binary_xml::XmlEvent::Start(element) if element.name == "selector" => {
                    in_selector = true;
                }
                crate::binary_xml::XmlEvent::Start(element)
                    if element.name == "item" && in_selector =>
                {
                    let Some(color_attr) = element.attribute("color") else {
                        continue;
                    };
                    let Some(base_color) = self.resolve_csl_xml_color_value(
                        &color_attr.value,
                        theme_context,
                        depth + 1,
                    )?
                    else {
                        continue;
                    };
                    let alpha_mod = element
                        .attribute("alpha")
                        .and_then(|attr| {
                            self.resolve_csl_xml_float_value(&attr.value, theme_context)
                        })
                        .unwrap_or(1.0);
                    let color = modulate_color_alpha(base_color, alpha_mod);
                    let mut spec = Vec::new();
                    for attr in &element.attributes {
                        if matches!(attr.name.as_str(), "color" | "alpha" | "lStar") {
                            continue;
                        }
                        let Some(attr_id) = self.state_attribute_id(&attr.name) else {
                            continue;
                        };
                        if attr_id == 0 {
                            continue;
                        }
                        let positive = match attr.value {
                            crate::binary_xml::XmlValue::Boolean(b) => b,
                            crate::binary_xml::XmlValue::Integer(v) => v != 0,
                            _ => continue,
                        };
                        let id = attr_id as i32;
                        spec.push(if positive { id } else { id.wrapping_neg() });
                    }
                    entries.push((spec, color as i32));
                }
                _ => {}
            }
        }
        (!entries.is_empty()).then_some(entries).map(Ok).transpose()
    }

    fn resolve_csl_xml_color_value(
        &self,
        value: &crate::binary_xml::XmlValue,
        theme_context: Option<&DexValue>,
        depth: usize,
    ) -> Result<Option<u32>> {
        if depth >= 8 {
            return Ok(None);
        }
        match value {
            crate::binary_xml::XmlValue::Color(c) | crate::binary_xml::XmlValue::Hex(c) => {
                Ok(Some(*c))
            }
            crate::binary_xml::XmlValue::Integer(v) => Ok(Some(*v as u32)),
            crate::binary_xml::XmlValue::Reference(res_id) if *res_id > 0 => {
                match self.resolve_color_resource(*res_id)? {
                    Some(ResolvedColorResource::Integer(c)) => Ok(Some(c)),
                    _ => Ok(None),
                }
            }
            crate::binary_xml::XmlValue::AttributeReference(attr_id) if *attr_id > 0 => {
                let resolved = theme_context
                    .cloned()
                    .or_else(|| self.active_activity_receiver())
                    .and_then(|ctx| self.resolve_theme_attribute(&ctx, *attr_id));
                match resolved {
                    Some(
                        resource_table::ResourcePrimitive::Color(c)
                        | resource_table::ResourcePrimitive::Hex(c),
                    ) => Ok(Some(c)),
                    Some(resource_table::ResourcePrimitive::Integer(v)) => Ok(Some(v as u32)),
                    Some(resource_table::ResourcePrimitive::Reference(res_id)) if res_id > 0 => {
                        match self.resolve_color_resource(res_id)? {
                            Some(ResolvedColorResource::Integer(c)) => Ok(Some(c)),
                            _ => Ok(None),
                        }
                    }
                    Some(resource_table::ResourcePrimitive::String(nested_path))
                        if nested_path.ends_with(".xml") =>
                    {
                        self.resolve_color_state_list_xml_default_color_inner(
                            &nested_path,
                            theme_context,
                            depth + 1,
                        )
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn resolve_csl_xml_float_value(
        &self,
        value: &crate::binary_xml::XmlValue,
        theme_context: Option<&DexValue>,
    ) -> Option<f32> {
        match value {
            crate::binary_xml::XmlValue::Float(bits) => Some(f32::from_bits(*bits)),
            crate::binary_xml::XmlValue::Integer(v) => Some(*v as f32),
            crate::binary_xml::XmlValue::Reference(res_id) if *res_id > 0 => {
                match self
                    .resolve_resource_primitive_references(*res_id, None)
                    .ok()??
                {
                    resource_table::ResourcePrimitive::Float(bits) => Some(f32::from_bits(bits)),
                    resource_table::ResourcePrimitive::Integer(v) => Some(v as f32),
                    _ => None,
                }
            }
            crate::binary_xml::XmlValue::AttributeReference(attr_id) if *attr_id > 0 => {
                let resolved = theme_context
                    .cloned()
                    .or_else(|| self.active_activity_receiver())
                    .and_then(|ctx| self.resolve_theme_attribute(&ctx, *attr_id))?;
                match resolved {
                    resource_table::ResourcePrimitive::Float(bits) => Some(f32::from_bits(bits)),
                    resource_table::ResourcePrimitive::Integer(v) => Some(v as f32),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    // cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
    fn inflate_color_state_list_xml(
        &self,
        path: &str,
        theme_context: Option<&DexValue>,
        depth: usize,
    ) -> Result<Option<DexValue>> {
        let Some(entries) = self.parse_color_state_list_xml_entries(path, theme_context, depth)?
        else {
            return Ok(None);
        };
        let mut default_color = entries[0].1;
        for (spec, color) in entries.iter().rev() {
            if spec.is_empty() {
                default_color = *color;
                break;
            }
        }
        let mut spec_arrays = Vec::with_capacity(entries.len());
        let mut colors = Vec::with_capacity(entries.len());
        for (spec, color) in entries {
            let row = self.allocate_filled_array(
                "[I".to_owned(),
                spec.into_iter().map(DexValue::Int).collect(),
            );
            spec_arrays.push(row);
            colors.push(DexValue::Int(color));
        }
        let specs_arr = self.allocate_filled_array("[[I".to_owned(), spec_arrays);
        let colors_arr = self.allocate_filled_array("[I".to_owned(), colors);
        let csl = self.allocate_object("Landroid/content/res/ColorStateList;".to_owned());
        let _ = self.write_stored_instance_field(
            &csl,
            &DexFieldId {
                class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
                type_descriptor: "[[I".to_owned(),
                name: "mStateSpecs".to_owned(),
            },
            specs_arr,
        );
        let _ = self.write_stored_instance_field(
            &csl,
            &DexFieldId {
                class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
                type_descriptor: "[I".to_owned(),
                name: "mColors".to_owned(),
            },
            colors_arr,
        );
        let _ = self.write_stored_instance_field(
            &csl,
            &color_state_list_default_color_field(),
            DexValue::Int(default_color),
        );
        Ok(Some(csl))
    }

    // cite: frameworks-base ColorStateList.java#inflate, onColorsChanged
    fn resolve_color_state_list_xml_default_color(&self, path: &str) -> Result<Option<u32>> {
        self.resolve_color_state_list_xml_default_color_inner(path, None, 0)
    }

    fn resolve_color_state_list_xml_default_color_inner(
        &self,
        path: &str,
        theme_context: Option<&DexValue>,
        depth: usize,
    ) -> Result<Option<u32>> {
        let Some(entries) = self.parse_color_state_list_xml_entries(path, theme_context, depth)?
        else {
            return Ok(None);
        };
        let mut chosen = entries[0].1;
        for (spec, color) in entries.iter().rev() {
            if spec.is_empty() {
                chosen = *color;
                break;
            }
        }
        Ok(Some(chosen as u32))
    }

    pub(crate) fn resolve_color_resource(
        &self,
        resource_id: u32,
    ) -> Result<Option<ResolvedColorResource>> {
        let Some(value) = self.resolve_resource_primitive_references(
            resource_id,
            Some(android_framework_color_resource),
        )?
        else {
            return Ok(None);
        };

        match value {
            resource_table::ResourcePrimitive::Color(value) => {
                Ok(Some(ResolvedColorResource::Integer(value)))
            }
            resource_table::ResourcePrimitive::Hex(value) => {
                Ok(Some(ResolvedColorResource::Integer(value)))
            }
            resource_table::ResourcePrimitive::Integer(value) => {
                Ok(Some(ResolvedColorResource::Integer(value as u32)))
            }
            resource_table::ResourcePrimitive::Boolean(value) => {
                Ok(Some(ResolvedColorResource::Integer(if value {
                    u32::MAX
                } else {
                    0
                })))
            }
            resource_table::ResourcePrimitive::Unknown { data_type, data }
                if (0x10..=0x1f).contains(&data_type) =>
            {
                Ok(Some(ResolvedColorResource::Integer(data)))
            }
            resource_table::ResourcePrimitive::String(path) if path.ends_with(".xml") => {
                if let Some(color) = self.resolve_color_state_list_xml_default_color(&path)? {
                    Ok(Some(ResolvedColorResource::Integer(color)))
                } else {
                    Ok(Some(ResolvedColorResource::Complex))
                }
            }
            resource_table::ResourcePrimitive::String(_) => {
                Ok(Some(ResolvedColorResource::Complex))
            }
            resource_table::ResourcePrimitive::Reference(0) => Ok(None),
            resource_table::ResourcePrimitive::Reference(next_resource_id) => Err(
                unresolved_terminal_reference_error(resource_id, next_resource_id),
            ),
            resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Dimension(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. } => Ok(None),
        }
    }

    pub(crate) fn resolve_dimension_resource_px(&self, resource_id: u32) -> Result<Option<f32>> {
        let Some(value) = self.resolve_resource_primitive_references(resource_id, None)? else {
            return Ok(None);
        };

        match value {
            resource_table::ResourcePrimitive::Dimension(value) => {
                Ok(Some(android_complex_dimension_to_px_float(value)))
            }
            resource_table::ResourcePrimitive::Reference(0) => Ok(None),
            resource_table::ResourcePrimitive::Reference(next_resource_id) => Err(
                unresolved_terminal_reference_error(resource_id, next_resource_id),
            ),
            resource_table::ResourcePrimitive::String(_)
            | resource_table::ResourcePrimitive::Attribute(_)
            | resource_table::ResourcePrimitive::Float(_)
            | resource_table::ResourcePrimitive::Fraction(_)
            | resource_table::ResourcePrimitive::Integer(_)
            | resource_table::ResourcePrimitive::Hex(_)
            | resource_table::ResourcePrimitive::Boolean(_)
            | resource_table::ResourcePrimitive::Color(_)
            | resource_table::ResourcePrimitive::Array(_)
            | resource_table::ResourcePrimitive::Bag(_)
            | resource_table::ResourcePrimitive::Unknown { .. } => Ok(None),
        }
    }

    pub(crate) fn resolve_resource_primitive_references(
        &self,
        resource_id: u32,
        framework_resource: Option<fn(u32) -> Option<resource_table::ResourcePrimitive>>,
    ) -> Result<Option<resource_table::ResourcePrimitive>> {
        let resource = self.resolve_resource_value_references(resource_id, framework_resource)?;

        Ok(resource.map(|resource| resource.value))
    }

    fn resolve_resource_value_references(
        &self,
        resource_id: u32,
        framework_resource: Option<fn(u32) -> Option<resource_table::ResourcePrimitive>>,
    ) -> Result<Option<ResourceValue>> {
        let initial =
            if let Some(value) = framework_resource.and_then(|resolve| resolve(resource_id)) {
                Some(ResourceValue {
                    resource_id,
                    type_name: String::new(),
                    key_name: String::new(),
                    value,
                })
            } else {
                self.resolve_resource_value(resource_id)?
            };
        let Some(initial) = initial else {
            return Ok(None);
        };
        // cite: frameworks-base AssetManager.java#getResourceValue
        // cite: frameworks-base AssetManager2.cpp#AssetManager2::GetResource
        if matches!(
            &initial.value,
            resource_table::ResourcePrimitive::Array(_) | resource_table::ResourcePrimitive::Bag(_)
        ) {
            return Ok(None);
        }

        resource_table::resolve_resource_value_references_for_resources_with(
            resource_id,
            |current_id| {
                if let Some(value) = framework_resource.and_then(|resolve| resolve(current_id)) {
                    return Ok(Some(ResourceValue {
                        resource_id: current_id,
                        type_name: String::new(),
                        key_name: String::new(),
                        value,
                    }));
                }

                let Some(mut resource) = self.resolve_resource_value(current_id)? else {
                    return Ok(None);
                };
                if matches!(
                    &resource.value,
                    resource_table::ResourcePrimitive::Array(_)
                        | resource_table::ResourcePrimitive::Bag(_)
                ) {
                    resource.value = resource_table::ResourcePrimitive::Reference(current_id);
                }
                Ok(Some(resource))
            },
        )
    }

    fn resolve_array_resource_value_references(
        &self,
        resource_id: u32,
    ) -> Result<Option<ResourceValue>> {
        resource_table::resolve_resource_value_references_for_resources_with(
            resource_id,
            |current_id| self.resolve_resource_value(current_id),
        )
    }

    pub(crate) fn resolve_typed_array_resource_reference(
        &self,
        resource_id: u32,
    ) -> Result<ResourceValue> {
        // cite: frameworks-base AttributeResolution.cpp#ResolveAttrs, ApplyStyle, RetrieveAttributes
        // cite: frameworks-base AssetManager2.cpp#AssetManager2::ResolveReference
        resource_table::resolve_resource_value_references_preserving_unresolved_with(
            resource_id,
            |current_id| {
                if let Some(value) = android_framework_typed_value_resource(current_id) {
                    return Ok(Some(ResourceValue {
                        resource_id: current_id,
                        type_name: String::new(),
                        key_name: String::new(),
                        value,
                    }));
                }

                let Some(mut resource) = self.resolve_resource_value(current_id)? else {
                    return Ok(None);
                };
                // cite: frameworks-base AssetManager2.cpp#AssetManager2::GetResource, AssetManager2::ResolveReference
                if matches!(
                    &resource.value,
                    resource_table::ResourcePrimitive::Array(_)
                        | resource_table::ResourcePrimitive::Bag(_)
                ) {
                    resource.value = resource_table::ResourcePrimitive::Reference(current_id);
                }
                Ok(Some(resource))
            },
        )?
        .ok_or_else(|| resource_type_error("typed value", resource_id))
    }

    // cite: frameworks-base Resources.java#NotFoundException
    pub(crate) fn resource_not_found_exception(&self, detail_message: impl ToString) -> DexValue {
        self.allocate_generated_exception(DexGeneratedException {
            class_descriptor: "Landroid/content/res/Resources$NotFoundException;".to_owned(),
            detail_message: Some(detail_message.to_string()),
        })
    }

    pub(crate) fn resource_not_found_for_request(
        &self,
        invocation: &DexInvocation,
        resource_kind: &str,
    ) -> DexValue {
        let detail_message = match invocation.arguments.get(1) {
            Some(DexValue::Int(resource_id)) => {
                format!("{resource_kind} resource ID #0x{resource_id:08x} was not found")
            }
            Some(value) => {
                format!("{resource_kind} resource request has a non-integer resource ID: {value}")
            }
            None => format!("{resource_kind} resource request has no resource ID"),
        };
        self.resource_not_found_exception(detail_message)
    }

    pub(crate) fn load_xml_parser_state(&self, resource_id: i32) -> Result<XmlParserState> {
        if resource_id <= 0 {
            return Err(FenestraError::new(format!(
                "XML parser resource ID must be positive\nresource id: {resource_id}"
            )));
        }

        let apk = self.cached_apk().ok_or_else(|| {
            FenestraError::new("XML parser requested but APK archive is unavailable")
        })?;
        let resource_id = resource_id as u32;
        let resource = self.resolve_resource_file(resource_id)?.ok_or_else(|| {
            FenestraError::new(format!(
                "XML parser resource 0x{resource_id:08x} was not found in resources.arsc"
            ))
        })?;
        let events = apk.read_xml_events(&resource.path)?.to_vec();

        Ok(XmlParserState {
            resource_id: resource_id as i32,
            events,
            position: XmlParserPosition::StartDocument,
            closed: false,
        })
    }

    pub(crate) fn raw_resource_bytes(&self, invocation: &DexInvocation) -> Option<Vec<u8>> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let DexValue::Int(resource_id) = invocation.arguments[1] else {
            return None;
        };
        self.read_raw_resource_bytes(resource_id).ok()
    }

    pub(crate) fn read_raw_resource_with_path(
        &self,
        resource_id: i32,
    ) -> Result<Option<(String, Vec<u8>)>> {
        if resource_id <= 0 {
            return Ok(None);
        }
        let Some(apk) = self.cached_apk() else {
            return Ok(None);
        };
        let Some(resource) = self.resolve_resource_file(resource_id as u32)? else {
            return Ok(None);
        };
        let Some(bytes) = apk.read_optional_file(&resource.path)? else {
            return Ok(None);
        };
        Ok(Some((resource.path, bytes.to_vec())))
    }

    fn read_raw_resource_bytes(&self, resource_id: i32) -> Result<Vec<u8>> {
        if resource_id <= 0 {
            return Err(FenestraError::new(format!(
                "openRawResource id must be positive\nresource id: {resource_id}"
            )));
        }
        let apk = self.cached_apk().ok_or_else(|| {
            FenestraError::new("openRawResource requested but APK archive is unavailable")
        })?;
        let resource = self
            .resolve_resource_file(resource_id as u32)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "openRawResource resource 0x{:08x} was not found in resources.arsc",
                    resource_id as u32
                ))
            })?;
        Ok(apk.read_required_file(&resource.path)?.to_vec())
    }

    pub(crate) fn record_menu_inflate(&self, invocation: &DexInvocation) -> Result<()> {
        if invocation.arguments.len() != 3 {
            return Err(FenestraError::new(format!(
                "MenuInflater.inflate expected 3 arguments, got {}",
                invocation.arguments.len()
            )));
        }

        let DexValue::Int(resource_id) = invocation.arguments[1] else {
            return Err(FenestraError::new(format!(
                "MenuInflater.inflate requires an integer menu resource ID\nargument: {}",
                invocation.arguments[1]
            )));
        };
        let menu = match &invocation.arguments[2] {
            DexValue::Object(_) | DexValue::Reference(_) => invocation.arguments[2].clone(),
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => {
                return Err(FenestraError::new(format!(
                    "MenuInflater.inflate requires an object-backed Menu\nargument: {}",
                    invocation.arguments[2]
                )));
            }
        };
        let runtime_menu = self.parse_menu_resource(resource_id)?;
        let menu_key = map_identity_key(&menu);

        self.framework()
            .app
            .borrow_mut()
            .menus
            .insert(menu_key, runtime_menu);

        Ok(())
    }

    pub(crate) fn sync_inflated_menu_items(&self, invocation: &DexInvocation) -> Result<()> {
        if invocation.arguments.len() != 3 {
            return Ok(());
        }

        let menu = invocation.arguments[2].clone();
        let menu_key = map_identity_key(&menu);
        let parsed_items = {
            let runtime = self.framework().app.borrow();
            let Some(menu) = runtime.menus.get(&menu_key) else {
                return Ok(());
            };
            menu.items.clone()
        };
        let item_values = self.menu_item_values_for_menu(&menu_key, 0)?;

        for (item_value, parsed_item) in item_values.into_iter().zip(parsed_items) {
            self.write_menu_item_bootstrap_fields(&item_value, &parsed_item);
        }

        Ok(())
    }

    pub(crate) fn parse_menu_resource(&self, resource_id: i32) -> Result<RuntimeMenu> {
        let events = self.required_xml_resource_events(resource_id, "menu")?;
        let resources = self.resources().ok_or_else(|| {
            FenestraError::new("menu XML parser requested but APK resources.arsc is unavailable")
        })?;
        let items = runtime_menu_items_from_events_for_config(
            resource_id,
            &events,
            resources,
            self.resource_table().map(std::sync::Arc::as_ref),
            self.resource_resolution_config(),
        )?;

        Ok(RuntimeMenu { resource_id, items })
    }

    pub(crate) fn required_xml_resource_events(
        &self,
        resource_id: i32,
        expected_type: &str,
    ) -> Result<Vec<XmlEvent>> {
        if resource_id <= 0 {
            return Err(FenestraError::new(format!(
                "XML resource ID must be positive\nresource id: {resource_id}"
            )));
        }

        let apk = self.cached_apk().ok_or_else(|| {
            FenestraError::new("XML resource requested but APK archive is unavailable")
        })?;
        let resource_id_u32 = resource_id as u32;
        let resource = self
            .resolve_resource_file(resource_id_u32)?
            .ok_or_else(|| {
                FenestraError::new(format!(
                    "XML resource 0x{resource_id_u32:08x} was not found in resources.arsc"
                ))
            })?;

        if resource.type_name != expected_type {
            return Err(FenestraError::new(format!(
                "XML resource 0x{resource_id_u32:08x} resolved to `{}` but `{expected_type}` was required",
                resource.type_name
            )));
        }

        Ok(apk.read_xml_events(&resource.path)?.to_vec())
    }

    pub(crate) fn menu_item_values_for_menu(
        &self,
        menu_key: &str,
        depth: usize,
    ) -> Result<Vec<DexValue>> {
        let mut candidate_lists = Vec::new();

        if let Some(fields) = self.raw_fields_of_owner(menu_key) {
            for (_field, value) in fields {
                if self.value_matches_type(&value, "Ljava/util/List;") {
                    candidate_lists.push(self.java_collection_values(&value, depth)?.map_err(
                        |thrown| FenestraError::new(format!("menu item list {thrown}")),
                    )?);
                }
            }
        }

        Ok(candidate_lists
            .into_iter()
            .max_by_key(Vec::len)
            .unwrap_or_default())
    }

    pub(crate) fn write_menu_item_bootstrap_fields(
        &self,
        item: &DexValue,
        parsed_item: &RuntimeMenuItem,
    ) {
        let Some(class_descriptor) = value_class_descriptor(item) else {
            return;
        };
        let item_id_field = DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: "I".to_owned(),
            name: "a".to_owned(),
        };
        let title_field = DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
            name: "e".to_owned(),
        };
        let on_click_field = DexFieldId {
            class_descriptor: class_descriptor.to_owned(),
            type_descriptor: "Landroid/view/MenuItem$OnMenuItemClickListener;".to_owned(),
            name: "p".to_owned(),
        };

        self.write_stored_instance_field(item, &item_id_field, DexValue::Int(parsed_item.item_id));
        self.write_stored_instance_field(
            item,
            &title_field,
            DexValue::String(std::rc::Rc::from(parsed_item.title.clone())),
        );
        if let Some(method_name) = &parsed_item.on_click {
            self.write_stored_instance_field(
                item,
                &on_click_field,
                synthetic_menu_item_on_click_listener(method_name),
            );
        }
    }

    pub(crate) fn xml_pull_parser_event_type(&self, invocation: &DexInvocation) -> Option<i32> {
        let parser_key = xml_parser_receiver_key(invocation)?;
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;

        xml_parser_event_type(parser)
    }

    pub(crate) fn xml_pull_parser_next(&self, invocation: &DexInvocation) -> Option<i32> {
        let parser_key = xml_parser_receiver_key(invocation)?;
        let mut runtime = self.framework().resources.borrow_mut();
        let parser = runtime.xml_parsers.get_mut(&parser_key)?;

        if parser.closed {
            return None;
        }

        parser.position = match parser.position {
            XmlParserPosition::StartDocument if parser.events.is_empty() => {
                XmlParserPosition::EndDocument
            }
            XmlParserPosition::StartDocument => XmlParserPosition::Event(0),
            XmlParserPosition::Event(index) if index + 1 < parser.events.len() => {
                XmlParserPosition::Event(index + 1)
            }
            XmlParserPosition::Event(_) | XmlParserPosition::EndDocument => {
                XmlParserPosition::EndDocument
            }
        };

        xml_parser_event_type(parser)
    }

    pub(crate) fn xml_pull_parser_name(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let parser_key = xml_parser_receiver_key(invocation)?;
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;

        if parser.closed {
            return None;
        }

        let XmlParserPosition::Event(index) = parser.position else {
            return Some(DexValue::Null);
        };
        let event = parser.events.get(index)?;
        let name = match event {
            XmlEvent::Start(element) => element.name.clone(),
            XmlEvent::End(element) => element.name.clone(),
        };

        Some(DexValue::String(std::rc::Rc::from(name)))
    }

    pub(crate) fn xml_pull_parser_depth(&self, invocation: &DexInvocation) -> Option<i32> {
        let parser_key = xml_parser_receiver_key(invocation)?;
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;

        xml_parser_depth(parser)
    }

    pub(crate) fn xml_pull_parser_attribute_value(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        let parser_key = xml_parser_receiver_key(invocation)?;
        let namespace = optional_string_argument(&invocation.arguments[1])?;
        let DexValue::String(name) = &invocation.arguments[2] else {
            return None;
        };
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;

        if parser.closed {
            return None;
        }

        let XmlParserPosition::Event(index) = parser.position else {
            return Some(DexValue::Null);
        };
        let Some(XmlEvent::Start(element)) = parser.events.get(index) else {
            return Some(DexValue::Null);
        };
        let Some(attribute) = element.attributes.iter().find(|attribute| {
            attribute.name == **name
                && namespace.as_deref().map_or(true, |namespace| {
                    attribute.namespace.as_deref() == Some(namespace)
                })
        }) else {
            return Some(DexValue::Null);
        };

        Some(DexValue::String(std::rc::Rc::from(
            attribute.value.as_text(),
        )))
    }

    // cite: frameworks-base XmlBlock.java#getClassAttribute
    pub(crate) fn xml_attribute_set_class_attribute(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let parser_key = xml_parser_receiver_key(invocation)?;
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;
        if parser.closed {
            return None;
        }
        let XmlParserPosition::Event(index) = parser.position else {
            return Some(DexValue::Null);
        };
        let Some(XmlEvent::Start(element)) = parser.events.get(index) else {
            return Some(DexValue::Null);
        };
        let Some(attribute) = element
            .attributes
            .iter()
            .find(|attribute| attribute.namespace.is_none() && attribute.name == "class")
        else {
            return Some(DexValue::Null);
        };
        Some(DexValue::String(std::rc::Rc::from(
            attribute.value.as_text(),
        )))
    }

    // cite: frameworks-base XmlBlock.java#getAttributeCount
    pub(crate) fn xml_attribute_set_count(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }
        let parser_key = xml_parser_receiver_key(invocation)?;
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;
        if parser.closed {
            return None;
        }
        let XmlParserPosition::Event(index) = parser.position else {
            return Some(-1);
        };
        let Some(XmlEvent::Start(element)) = parser.events.get(index) else {
            return Some(-1);
        };
        Some(element.attributes.len() as i32)
    }

    // cite: frameworks-base XmlBlock.java#getAttributeNameResource
    pub(crate) fn xml_attribute_set_name_resource(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        let DexValue::Int(attr_index) = invocation.arguments[1] else {
            return None;
        };
        let parser_key = xml_parser_receiver_key(invocation)?;
        let (resource_id, event_index, attr_name) = {
            let runtime = self.framework().resources.borrow();
            let parser = runtime.xml_parsers.get(&parser_key)?;
            if parser.closed {
                return None;
            }
            let XmlParserPosition::Event(event_index) = parser.position else {
                return Some(0);
            };
            let Some(XmlEvent::Start(element)) = parser.events.get(event_index) else {
                return Some(0);
            };
            let attr_name = usize::try_from(attr_index)
                .ok()
                .and_then(|idx| element.attributes.get(idx))
                .map(|attr| attr.name.clone());
            (parser.resource_id, event_index, attr_name)
        };
        let Ok(attr_idx) = usize::try_from(attr_index) else {
            return Some(0);
        };
        let cached = self
            .framework()
            .resources
            .borrow()
            .xml_parser_attr_resource_ids
            .get(&parser_key)
            .and_then(|events| events.get(event_index))
            .and_then(|ids| ids.get(attr_idx))
            .copied();
        if let Some(id) = cached {
            return Some(id as i32);
        }
        if resource_id > 0 {
            if let (Some(apk), Ok(Some(resource))) = (
                self.cached_apk(),
                self.resolve_resource_file(resource_id as u32),
            ) {
                if let Ok(bytes) = apk.read_required_file(&resource.path) {
                    if let Ok(ids_by_event) =
                        binary_xml::parse_binary_xml_attribute_resource_ids(&bytes)
                    {
                        let found = ids_by_event
                            .get(event_index)
                            .and_then(|ids| ids.get(attr_idx))
                            .copied()
                            .unwrap_or(0);
                        self.framework()
                            .resources
                            .borrow_mut()
                            .xml_parser_attr_resource_ids
                            .insert(parser_key, ids_by_event);
                        return Some(found as i32);
                    }
                }
            }
        }
        if let Some(name) = attr_name {
            if let Some(table) = self
                .cached_apk()
                .and_then(|apk| apk.resources().ok().flatten())
            {
                if let Ok(Some(id)) = table.find_resource_id("attr", &name) {
                    return Some(id as i32);
                }
            }
        }
        Some(0)
    }

    // cite: frameworks-base XmlBlock.java#getAttributeBooleanValue
    pub(crate) fn xml_attribute_set_boolean_value(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let DexValue::Int(attr_index) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(default_value) = invocation.arguments[2] else {
            return None;
        };
        let default_bool = i32::from(default_value != 0);
        let parser_key = xml_parser_receiver_key(invocation)?;
        let runtime = self.framework().resources.borrow();
        let parser = runtime.xml_parsers.get(&parser_key)?;
        if parser.closed {
            return None;
        }
        let XmlParserPosition::Event(event_index) = parser.position else {
            return Some(default_bool);
        };
        let Some(XmlEvent::Start(element)) = parser.events.get(event_index) else {
            return Some(default_bool);
        };
        let Some(attribute) = usize::try_from(attr_index)
            .ok()
            .and_then(|idx| element.attributes.get(idx))
        else {
            return Some(default_bool);
        };
        let result = match &attribute.value {
            binary_xml::XmlValue::Boolean(value) => *value,
            binary_xml::XmlValue::Integer(value) => *value != 0,
            binary_xml::XmlValue::Hex(value) | binary_xml::XmlValue::Color(value) => *value != 0,
            binary_xml::XmlValue::String(text) => {
                if text.eq_ignore_ascii_case("true") {
                    true
                } else if text.eq_ignore_ascii_case("false") {
                    false
                } else {
                    default_value != 0
                }
            }
            _ => default_value != 0,
        };
        Some(i32::from(result))
    }

    pub(crate) fn xml_resource_parser_close(&self, invocation: &DexInvocation) -> Option<()> {
        let parser_key = xml_parser_receiver_key(invocation)?;
        let mut runtime = self.framework().resources.borrow_mut();
        let parser = runtime.xml_parsers.get_mut(&parser_key)?;

        parser.closed = true;

        Some(())
    }

    pub(crate) fn context_string_resource(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexValue>> {
        let Some(resource_id) = resources_int_resource_id(invocation) else {
            return Ok(None);
        };
        if resource_id <= 0 {
            return Err(invalid_resource_id_error("string", resource_id));
        }

        let text = self
            .resolve_string_resource_text(resource_id as u32)?
            .ok_or_else(|| resource_type_error("string", resource_id as u32))?;

        Ok(Some(DexValue::String(std::rc::Rc::from(text))))
    }

    pub(crate) fn resources_get_string_array(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<DexValue>> {
        let Some(resource_id) = resources_int_resource_id(invocation) else {
            return Ok(None);
        };
        if resource_id <= 0 {
            return Err(invalid_resource_id_error("string array", resource_id));
        }

        let values = self
            .resolve_text_array_resource(resource_id as u32)?
            .ok_or_else(|| resource_type_error("string array", resource_id as u32))?;
        let values = values
            .into_iter()
            .map(|value| {
                value
                    .map(|value| DexValue::String(value.into()))
                    .unwrap_or(DexValue::Null)
            })
            .collect();

        Ok(Some(self.allocate_filled_array(
            "[Ljava/lang/String;".to_owned(),
            values,
        )))
    }

    pub(crate) fn color_state_list_value_of(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let DexValue::Int(color) = invocation.arguments[0] else {
            return None;
        };

        Some(self.color_state_list_of(color))
    }

    // cite: frameworks-base ColorStateList.java#valueOf
    pub(crate) fn color_state_list_of(&self, color: i32) -> DexValue {
        let color_state_list =
            self.allocate_object("Landroid/content/res/ColorStateList;".to_owned());
        self.write_stored_instance_field(
            &color_state_list,
            &color_state_list_default_color_field(),
            DexValue::Int(color),
        );
        color_state_list
    }

    pub(crate) fn color_state_list_get_default_color(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i32> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        let DexValue::Int(color) = self.read_stored_instance_field(
            &invocation.arguments[0],
            &color_state_list_default_color_field(),
        )?
        else {
            return None;
        };

        Some(color)
    }
}

// cite: frameworks-base public-final.xml#state_focused, state_window_focused, state_enabled, state_checkable, state_checked, state_selected, state_active, state_pressed, state_activated, state_hovered
fn android_state_attr_resource_id(name: &str) -> Option<u32> {
    match name {
        "state_focused" => Some(0x0101_009c),
        "state_window_focused" => Some(0x0101_009d),
        "state_enabled" => Some(0x0101_009e),
        "state_checkable" => Some(0x0101_009f),
        "state_checked" => Some(0x0101_00a0),
        "state_selected" => Some(0x0101_00a1),
        "state_active" => Some(0x0101_00a2),
        "state_pressed" => Some(0x0101_00a7),
        "state_activated" => Some(0x0101_02fe),
        "state_hovered" => Some(0x0101_0367),
        _ => None,
    }
}

// cite: frameworks-base ColorStateList.java#inflate
fn modulate_color_alpha(base_color: u32, alpha_mod: f32) -> u32 {
    if (alpha_mod - 1.0).abs() < f32::EPSILON {
        return base_color;
    }
    let base_alpha = ((base_color >> 24) & 0xff) as f32;
    let modulated = (base_alpha * alpha_mod + 0.5).clamp(0.0, 255.0) as u32;
    (base_color & 0x00ff_ffff) | (modulated << 24)
}

pub(crate) fn color_state_list_default_color_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/res/ColorStateList;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "defaultColor".to_owned(),
    }
}

pub(crate) fn drawable_resource_value(resource_id: u32) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/graphics/drawable/Drawable;:resource:{resource_id}"
    )))
}

impl dyn FrameworkVm + '_ {
    // cite: frameworks-base ResourcesImpl.java#loadDrawableForCookie
    // cite: frameworks-base DrawableInflater.java#inflateFromTag
    pub(crate) fn drawable_resource_value(&self, resource_id: u32) -> DexValue {
        if let Some(drawable) = self.bitmap_drawable_resource_value(resource_id) {
            return drawable;
        }
        if let Some(descriptor) = self.xml_drawable_class_descriptor(resource_id) {
            return DexValue::Reference(std::rc::Rc::from(format!(
                "{descriptor}:resource:{resource_id}"
            )));
        }
        drawable_resource_value(resource_id)
    }

    // cite: frameworks-base DrawableInflater.java#inflateFromTag
    fn xml_drawable_class_descriptor(&self, resource_id: u32) -> Option<&'static str> {
        let apk = self.cached_apk()?;
        let resource = self.resolve_resource_file(resource_id).ok()??;
        if !resource.path.ends_with(".xml") {
            return None;
        }
        let events = apk.read_xml_events(&resource.path).ok()?;
        let root_tag = events.iter().find_map(|event| match event {
            XmlEvent::Start(element) => Some(element.name.as_str()),
            _ => None,
        })?;
        match root_tag {
            "vector" => Some("Landroid/graphics/drawable/VectorDrawable;"),
            "animated-vector" => Some("Landroid/graphics/drawable/AnimatedVectorDrawable;"),
            "shape" => Some("Landroid/graphics/drawable/GradientDrawable;"),
            "selector" => Some("Landroid/graphics/drawable/StateListDrawable;"),
            "animated-selector" => Some("Landroid/graphics/drawable/AnimatedStateListDrawable;"),
            "layer-list" => Some("Landroid/graphics/drawable/LayerDrawable;"),
            "ripple" => Some("Landroid/graphics/drawable/RippleDrawable;"),
            "color" => Some("Landroid/graphics/drawable/ColorDrawable;"),
            "inset" => Some("Landroid/graphics/drawable/InsetDrawable;"),
            "bitmap" => Some("Landroid/graphics/drawable/BitmapDrawable;"),
            _ => None,
        }
    }

    pub(crate) fn bitmap_drawable_get_bitmap(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        self.read_stored_instance_field(&invocation.arguments[0], &bitmap_drawable_bitmap_field())
    }

    fn bitmap_drawable_resource_value(&self, resource_id: u32) -> Option<DexValue> {
        let resource = self.resolve_resource_file(resource_id).ok()??;
        if !is_encoded_bitmap_resource_path(&resource.path) {
            return None;
        }

        let bytes = self.read_raw_resource_bytes(resource_id as i32).ok()?;
        let drawable = self.bitmap_drawable_of_encoded_image(bytes)?;
        self.write_stored_instance_field(
            &drawable,
            &bitmap_drawable_resource_id_field(),
            DexValue::Int(resource_id as i32),
        )
        .then_some(drawable)
    }

    pub(crate) fn bitmap_drawable_of_encoded_image(&self, bytes: Vec<u8>) -> Option<DexValue> {
        let (width, height) = encoded_bitmap_dimensions(&bytes)?;
        let drawable =
            self.allocate_object("Landroid/graphics/drawable/BitmapDrawable;".to_owned());
        let bitmap = self.allocate_object("Landroid/graphics/Bitmap;".to_owned());

        // cite: frameworks-base BitmapFactory.java#decodeResource, decodeResourceStream
        // cite: frameworks-base BitmapDrawable.java#BitmapDrawable, getBitmap
        self.write_stored_instance_field(
            &bitmap,
            &bitmap_int_field("width"),
            DexValue::Int(width as i32),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &bitmap,
            &bitmap_int_field("height"),
            DexValue::Int(height as i32),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &bitmap,
            &bitmap_object_field("config", "Landroid/graphics/Bitmap$Config;"),
            DexValue::Reference(std::rc::Rc::from(
                "Landroid/graphics/Bitmap$Config;.ARGB_8888",
            )),
        )
        .then_some(())?;
        self.write_stored_instance_field(
            &drawable,
            &bitmap_drawable_bitmap_field(),
            bitmap.clone(),
        )
        .then_some(())?;
        self.framework()
            .graphics
            .borrow_mut()
            .bitmap_encoded_images
            .insert(map_identity_key(&bitmap), bytes);

        Some(drawable)
    }
}

pub(crate) fn bitmap_drawable_bitmap_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/BitmapDrawable;".to_owned(),
        type_descriptor: "Landroid/graphics/Bitmap;".to_owned(),
        name: "bitmap".to_owned(),
    }
}

pub(crate) fn bitmap_drawable_resource_id_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/graphics/drawable/BitmapDrawable;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "aesopfenestraSourceResourceId".to_owned(),
    }
}

fn is_encoded_bitmap_resource_path(path: &str) -> bool {
    path.rsplit('.').next().is_some_and(|extension| {
        matches!(
            extension.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp"
        )
    })
}

fn encoded_bitmap_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    png_dimensions(bytes)
        .or_else(|| jpeg_dimensions(bytes))
        .or_else(|| webp_dimensions(bytes))
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[0..8] != PNG_SIGNATURE {
        return None;
    }

    positive_dimensions(
        u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
        u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
    )
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return None;
    }

    let mut offset = 2;
    while offset + 3 < bytes.len() {
        while offset < bytes.len() && bytes[offset] != 0xff {
            offset += 1;
        }
        while offset < bytes.len() && bytes[offset] == 0xff {
            offset += 1;
        }
        if offset >= bytes.len() {
            return None;
        }

        let marker = bytes[offset];
        offset += 1;
        if matches!(marker, 0xd8 | 0xd9 | 0x01) || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if offset + 1 >= bytes.len() {
            return None;
        }

        let segment_len = u16::from_be_bytes([bytes[offset], bytes[offset + 1]]) as usize;
        if segment_len < 2 || offset + segment_len > bytes.len() {
            return None;
        }
        if is_jpeg_start_of_frame(marker) && segment_len >= 7 {
            let height = u16::from_be_bytes([bytes[offset + 3], bytes[offset + 4]]) as u32;
            let width = u16::from_be_bytes([bytes[offset + 5], bytes[offset + 6]]) as u32;
            return positive_dimensions(width, height);
        }

        offset += segment_len;
    }

    None
}

fn is_jpeg_start_of_frame(marker: u8) -> bool {
    matches!(
        marker,
        0xc0 | 0xc1 | 0xc2 | 0xc3 | 0xc5 | 0xc6 | 0xc7 | 0xc9 | 0xca | 0xcb | 0xcd | 0xce | 0xcf
    )
}

fn webp_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }

    match &bytes[12..16] {
        b"VP8X" if bytes.len() >= 30 => {
            let width = 1
                + u32::from(bytes[24])
                + (u32::from(bytes[25]) << 8)
                + (u32::from(bytes[26]) << 16);
            let height = 1
                + u32::from(bytes[27])
                + (u32::from(bytes[28]) << 8)
                + (u32::from(bytes[29]) << 16);
            positive_dimensions(width, height)
        }
        b"VP8 " if bytes.len() >= 30 && bytes[23..26] == [0x9d, 0x01, 0x2a] => {
            let width = u16::from_le_bytes([bytes[26], bytes[27]]) as u32 & 0x3fff;
            let height = u16::from_le_bytes([bytes[28], bytes[29]]) as u32 & 0x3fff;
            positive_dimensions(width, height)
        }
        b"VP8L" if bytes.len() >= 25 && bytes[20] == 0x2f => {
            let bits = u32::from(bytes[21])
                | (u32::from(bytes[22]) << 8)
                | (u32::from(bytes[23]) << 16)
                | (u32::from(bytes[24]) << 24);
            let width = (bits & 0x3fff) + 1;
            let height = ((bits >> 14) & 0x3fff) + 1;
            positive_dimensions(width, height)
        }
        _ => None,
    }
}

fn positive_dimensions(width: u32, height: u32) -> Option<(u32, u32)> {
    (width > 0 && height > 0 && width <= i32::MAX as u32 && height <= i32::MAX as u32)
        .then_some((width, height))
}

pub(crate) fn measure_spec_size(spec: i32) -> i32 {
    spec & 0x3fff_ffff
}

// cite: frameworks-base View.java#MeasureSpec
pub(crate) fn measure_spec_is_exactly(spec: i32) -> bool {
    (spec as u32) & 0xc000_0000 == 0x4000_0000
}

#[cfg(test)]
pub(crate) fn xml_resource_parser_reference(resource_id: i32) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/content/res/XmlResourceParser;:layout/{resource_id}"
    )))
}

fn optional_string_argument(value: &DexValue) -> Option<Option<String>> {
    match value {
        DexValue::Null | DexValue::Int(0) => Some(None),
        DexValue::String(value) if value.is_empty() => Some(None),
        DexValue::String(value) => Some(Some(value.clone().to_string())),
        DexValue::Uninitialized
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => None,
    }
}

pub(crate) fn xml_parser_receiver_key(invocation: &DexInvocation) -> Option<String> {
    if invocation.arguments.is_empty() {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {
            Some(map_identity_key(&invocation.arguments[0]))
        }
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

pub(crate) fn xml_parser_event_type(parser: &XmlParserState) -> Option<i32> {
    if parser.closed {
        return None;
    }

    match parser.position {
        XmlParserPosition::StartDocument => Some(XML_PULL_START_DOCUMENT),
        XmlParserPosition::EndDocument => Some(XML_PULL_END_DOCUMENT),
        XmlParserPosition::Event(index) => match parser.events.get(index)? {
            XmlEvent::Start(_) => Some(XML_PULL_START_TAG),
            XmlEvent::End(_) => Some(XML_PULL_END_TAG),
        },
    }
}

pub(crate) fn xml_parser_depth(parser: &XmlParserState) -> Option<i32> {
    if parser.closed {
        return None;
    }

    let XmlParserPosition::Event(current_index) = parser.position else {
        return Some(0);
    };

    let mut depth = 0_i32;

    for (index, event) in parser.events.iter().enumerate() {
        if index > current_index {
            break;
        }

        match event {
            XmlEvent::Start(_) => {
                depth = depth.saturating_add(1);
                if index == current_index {
                    return Some(depth);
                }
            }
            XmlEvent::End(_) => {
                if index == current_index {
                    return Some(depth);
                }
                depth = depth.saturating_sub(1);
            }
        }
    }

    Some(0)
}

#[cfg(test)]
pub(crate) fn runtime_menu_items_from_events(
    resource_id: i32,
    events: &[XmlEvent],
    resources: &[u8],
) -> Result<Vec<RuntimeMenuItem>> {
    runtime_menu_items_from_events_for_config(
        resource_id,
        events,
        resources,
        None,
        resource_table::ResourceResolutionConfig::default(),
    )
}

fn runtime_menu_items_from_events_for_config(
    resource_id: i32,
    events: &[XmlEvent],
    resources: &[u8],
    table: Option<&resource_table::ResourceTable>,
    config: resource_table::ResourceResolutionConfig,
) -> Result<Vec<RuntimeMenuItem>> {
    let mut items = Vec::new();

    for event in events {
        let XmlEvent::Start(element) = event else {
            continue;
        };
        if element.name != "item" {
            continue;
        }

        let position = items.len();
        let item_id =
            menu_item_id(element).unwrap_or_else(|| synthetic_menu_item_id(resource_id, position));
        let title = menu_item_title_for_config(element, resources, table, config)?;
        let enabled = menu_item_bool_attribute(element, "enabled").unwrap_or(true);
        let visible = menu_item_bool_attribute(element, "visible").unwrap_or(true);
        let on_click = menu_item_on_click(element)?;
        let icon_resource = menu_item_icon(element);
        let show_as_action = menu_item_show_as_action(element);

        items.push(RuntimeMenuItem {
            item_id,
            title,
            enabled,
            visible,
            on_click,
            icon_resource,
            show_as_action,
        });
    }

    Ok(items)
}

pub(crate) fn menu_item_id(element: &binary_xml::XmlStartElement) -> Option<i32> {
    let attribute = element.attribute("id")?;

    match &attribute.value {
        binary_xml::XmlValue::Reference(value) | binary_xml::XmlValue::Hex(value) => {
            i32::try_from(*value).ok()
        }
        binary_xml::XmlValue::Integer(value) => Some(*value),
        _ => None,
    }
}

pub(crate) fn synthetic_menu_item_id(resource_id: i32, position: usize) -> i32 {
    let resource_component = resource_id & 0x00ff_ffff;
    let position_component = i32::try_from(position).unwrap_or(i32::MAX - 1);

    -resource_component
        .saturating_add(position_component)
        .saturating_add(1)
}

fn menu_item_title_for_config(
    element: &binary_xml::XmlStartElement,
    resources: &[u8],
    table: Option<&resource_table::ResourceTable>,
    config: resource_table::ResourceResolutionConfig,
) -> Result<String> {
    let Some(attribute) = element.attribute("title") else {
        return Ok(String::new());
    };

    match &attribute.value {
        binary_xml::XmlValue::String(value) => Ok(value.clone()),
        binary_xml::XmlValue::Reference(resource_id) => {
            // cite: frameworks-base MenuInflater.java#readItem
            resolve_menu_string_resource_for_config(resources, table, *resource_id, config)
        }
        binary_xml::XmlValue::Null => Ok(String::new()),
        value => Err(FenestraError::new(format!(
            "menu item title has unsupported value `{value}`"
        ))),
    }
}

fn resolve_menu_string_resource_for_config(
    resources: &[u8],
    table: Option<&resource_table::ResourceTable>,
    resource_id: u32,
    config: resource_table::ResourceResolutionConfig,
) -> Result<String> {
    // cite: frameworks-base ResourceTypes.cpp#ResTable::getResource, ResTable::resolveReference
    let resource = match table {
        Some(table) => table.resolve_value_references_for_config(resource_id, config)?,
        None => resource_table::resolve_resource_value_references_for_config(
            resources,
            resource_id,
            config,
        )?,
    };
    let Some(resource) = resource else {
        return Err(FenestraError::new(format!(
            "menu title string resource 0x{resource_id:08x} was not found"
        )));
    };

    match resource.value {
        resource_table::ResourcePrimitive::String(value) => Ok(value),
        value => Err(FenestraError::new(format!(
            "menu title string resource 0x{resource_id:08x} has unsupported value {value:?}"
        ))),
    }
}

pub(crate) fn menu_item_icon(element: &binary_xml::XmlStartElement) -> Option<i32> {
    let attribute = element.attribute("icon")?;
    match &attribute.value {
        binary_xml::XmlValue::Reference(value) | binary_xml::XmlValue::Hex(value) => {
            i32::try_from(*value).ok()
        }
        binary_xml::XmlValue::Integer(value) => Some(*value),
        _ => None,
    }
}

pub(crate) fn menu_item_show_as_action(element: &binary_xml::XmlStartElement) -> i32 {
    let Some(attribute) = element.attribute("showAsAction") else {
        return 0;
    };
    match &attribute.value {
        binary_xml::XmlValue::Integer(value) => *value,
        binary_xml::XmlValue::Hex(value) => *value as i32,
        _ => 0,
    }
}

pub(crate) fn menu_item_bool_attribute(
    element: &binary_xml::XmlStartElement,
    name: &str,
) -> Option<bool> {
    element
        .attribute(name)
        .and_then(|attribute| attribute.value.as_bool())
}

pub(crate) fn menu_item_on_click(element: &binary_xml::XmlStartElement) -> Result<Option<String>> {
    let Some(attribute) = element.attribute("onClick") else {
        return Ok(None);
    };

    match &attribute.value {
        binary_xml::XmlValue::String(value) if value.is_empty() => Ok(None),
        binary_xml::XmlValue::String(value) => Ok(Some(value.clone())),
        binary_xml::XmlValue::Null => Ok(None),
        value => Err(FenestraError::new(format!(
            "menu item onClick has unsupported value `{value}`"
        ))),
    }
}

const MENU_ITEM_ON_CLICK_LISTENER_PREFIX: &str =
    "Landroid/view/MenuItem$OnMenuItemClickListener;:xml-on-click/";

pub(crate) fn synthetic_menu_item_on_click_listener(method_name: &str) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "{MENU_ITEM_ON_CLICK_LISTENER_PREFIX}{method_name}"
    )))
}

pub(crate) fn menu_item_on_click_listener_method_name(value: &DexValue) -> Option<&str> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    reference.strip_prefix(MENU_ITEM_ON_CLICK_LISTENER_PREFIX)
}

pub(crate) fn resources_int_resource_id(invocation: &DexInvocation) -> Option<i32> {
    if !matches!(invocation.arguments.len(), 2 | 3) {
        return None;
    }

    let DexValue::Int(resource_id) = invocation.arguments[1] else {
        return None;
    };

    Some(resource_id)
}

pub(crate) fn context_system_service(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let DexValue::String(service_name) = &invocation.arguments[1] else {
        return None;
    };
    // cite: frameworks-base SystemServiceRegistry.java#MediaMetricsManager, getServiceOrThrow
    if service_name.as_ref() == "media_metrics" {
        return Some(DexValue::Null);
    }
    let class_descriptor = system_service_runtime_descriptor(service_name)
        .unwrap_or("Landroid/content/SystemService;");

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "{class_descriptor}:{service_name}"
    ))))
}

pub(crate) fn context_system_service_by_class(invocation: &DexInvocation) -> Option<DexValue> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    let class_descriptor = class_reference_descriptor_from_value(&invocation.arguments[1])?;
    let service_name = system_service_name_for_class(class_descriptor)?;
    // cite: frameworks-base Context.java#getSystemService
    let runtime_descriptor =
        system_service_runtime_descriptor(service_name).unwrap_or(class_descriptor);

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "{runtime_descriptor}:{service_name}"
    ))))
}

// cite: frameworks-base SystemServiceRegistry.java#ACCESSIBILITY_SERVICE, AccessibilityManager, ACTIVITY_SERVICE, ActivityManager, APP_OPS_SERVICE, AppOpsManager, AUDIO_SERVICE, AudioManager, AUTOFILL_MANAGER_SERVICE, AutofillManager, CAPTIONING_SERVICE, CaptioningManager, CLIPBOARD_SERVICE, ClipboardManager, INPUT_METHOD_SERVICE, InputMethodManager, LAYOUT_INFLATER_SERVICE, LayoutInflater, LOCATION_SERVICE, LocationManager, NOTIFICATION_SERVICE, NotificationManager, SENSOR_SERVICE, SensorManager, UI_MODE_SERVICE, UiModeManager, VIBRATOR_MANAGER_SERVICE, VibratorManager, SystemVibratorManager, WINDOW_SERVICE, WindowManager, WindowManagerImpl
// cite: frameworks-base Context.java#getSystemService, ACTIVITY_SERVICE, AUDIO_SERVICE, CONNECTIVITY_SERVICE, LOCATION_SERVICE, NOTIFICATION_SERVICE, SENSOR_SERVICE, TELEPHONY_SERVICE
fn system_service_runtime_descriptor(service_name: &str) -> Option<&'static str> {
    match service_name {
        "accessibility" => Some("Landroid/view/accessibility/AccessibilityManager;"),
        "activity" => Some("Landroid/app/ActivityManager;"),
        "appops" => Some("Landroid/app/AppOpsManager;"),
        "audio" => Some("Landroid/media/AudioManager;"),
        "captioning" => Some("Landroid/view/accessibility/CaptioningManager;"),
        "autofill" => Some("Landroid/view/autofill/AutofillManager;"),
        "clipboard" => Some("Landroid/content/ClipboardManager;"),
        "connectivity" => Some("Landroid/net/ConnectivityManager;"),
        // cite: frameworks-base SystemServiceRegistry.java#DISPLAY_SERVICE, DisplayManager
        "display" => Some("Landroid/hardware/display/DisplayManager;"),
        "input_method" => Some("Landroid/view/inputmethod/InputMethodManager;"),
        "jobscheduler" => Some("Landroid/app/job/JobScheduler;"),
        "layout_inflater" => Some("Landroid/view/LayoutInflater;"),
        "location" => Some("Landroid/location/LocationManager;"),
        "notification" => Some("Landroid/app/NotificationManager;"),
        "phone" => Some("Landroid/telephony/TelephonyManager;"),
        "power" => Some("Landroid/os/PowerManager;"),
        "sensor" => Some("Landroid/hardware/SensorManager;"),
        "uimode" => Some("Landroid/app/UiModeManager;"),
        "user" => Some("Landroid/os/UserManager;"),
        "vibrator" => Some("Landroid/os/Vibrator;"),
        "vibrator_manager" => Some("Landroid/os/SystemVibratorManager;"),
        "window" => Some("Landroid/view/WindowManagerImpl;"),
        _ => None,
    }
}

// cite: frameworks-base SystemServiceRegistry.java#registerService
// cite: frameworks-base Context.java#ACTIVITY_SERVICE, AUDIO_SERVICE, CLIPBOARD_SERVICE, CONNECTIVITY_SERVICE, NOTIFICATION_SERVICE, SENSOR_SERVICE, TELEPHONY_SERVICE, VIBRATOR_SERVICE, VIBRATOR_MANAGER_SERVICE
pub(crate) fn system_service_name_for_class(class_descriptor: &str) -> Option<&'static str> {
    match class_descriptor {
        "Landroid/view/accessibility/AccessibilityManager;" => Some("accessibility"),
        "Landroid/app/ActivityManager;" => Some("activity"),
        "Landroid/app/AppOpsManager;" => Some("appops"),
        "Landroid/media/AudioManager;" => Some("audio"),
        "Landroid/view/accessibility/CaptioningManager;" => Some("captioning"),
        "Landroid/content/ClipboardManager;" | "Landroid/text/ClipboardManager;" => {
            Some("clipboard")
        }
        "Landroid/net/ConnectivityManager;" => Some("connectivity"),
        "Landroid/hardware/display/DisplayManager;" => Some("display"),
        "Landroid/view/autofill/AutofillManager;" => Some("autofill"),
        "Landroid/view/inputmethod/InputMethodManager;" => Some("input_method"),
        "Landroid/app/job/JobScheduler;" => Some("jobscheduler"),
        "Landroid/view/LayoutInflater;" => Some("layout_inflater"),
        "Landroid/location/LocationManager;" => Some("location"),
        "Landroid/app/NotificationManager;" => Some("notification"),
        "Landroid/telephony/TelephonyManager;" => Some("phone"),
        "Landroid/os/PowerManager;" => Some("power"),
        "Landroid/hardware/SensorManager;" => Some("sensor"),
        "Landroid/app/UiModeManager;" => Some("uimode"),
        "Landroid/os/UserManager;" => Some("user"),
        "Landroid/os/Vibrator;" => Some("vibrator"),
        "Landroid/os/VibratorManager;" => Some("vibrator_manager"),
        "Landroid/view/WindowManager;" => Some("window"),
        _ => None,
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn context_theme_wrapper_init(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        match &invocation.arguments[1] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        let DexValue::Int(theme_resource_id) = invocation.arguments[2] else {
            return None;
        };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &context_wrapper_base_field(),
            invocation.arguments[1].clone(),
        );
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &context_theme_wrapper_theme_resource_field(),
            DexValue::Int(theme_resource_id),
        );

        Some(())
    }

    pub(crate) fn context_wrapper_base_context(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 1 {
            return None;
        }

        match &invocation.arguments[0] {
            DexValue::Object(_) | DexValue::Reference(_) => {}
            DexValue::Uninitialized
            | DexValue::Null
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        }

        if let Some(base) =
            self.read_stored_instance_field(&invocation.arguments[0], &context_wrapper_base_field())
        {
            return Some(base);
        }

        // cite: frameworks-base Activity.java#attach
        // cite: frameworks-base ContextWrapper.java#attachBaseContext, getBaseContext
        let Some(base) = self.create_private_storage_context(
            &invocation.arguments[0],
            self.default_private_storage(),
        ) else {
            return Some(DexValue::Null);
        };
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &context_wrapper_base_field(),
            base.clone(),
        );
        Some(base)
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn context_obtain_styled_attributes(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        let theme = self.ensure_context_theme(&invocation.arguments[0])?;
        self.theme_obtain_styled_attributes_from_value(&theme, &invocation.arguments[1])
    }

    pub(crate) fn theme_obtain_styled_attributes(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 2 {
            return None;
        }
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }

        self.theme_obtain_styled_attributes_from_value(
            &invocation.arguments[0],
            &invocation.arguments[1],
        )
    }

    // cite: frameworks-base Context.java#obtainStyledAttributes
    pub(crate) fn context_obtain_styled_attributes_for_style(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let DexValue::Int(res_id) = invocation.arguments[1] else {
            return None;
        };
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[2])
        {
            return None;
        }

        let theme = self.ensure_context_theme(&invocation.arguments[0])?;
        self.theme_obtain_styled_attributes_with_style_from_value(
            &theme,
            res_id,
            &invocation.arguments[2],
        )
    }

    // cite: frameworks-base Resources.java#obtainStyledAttributes
    pub(crate) fn theme_obtain_styled_attributes_for_style(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        if invocation.arguments.len() != 3 {
            return None;
        }
        let DexValue::Int(res_id) = invocation.arguments[1] else {
            return None;
        };
        if !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[2])
        {
            return None;
        }

        self.theme_obtain_styled_attributes_with_style_from_value(
            &invocation.arguments[0],
            res_id,
            &invocation.arguments[2],
        )
    }

    fn theme_obtain_styled_attributes_from_value(
        &self,
        theme: &DexValue,
        styleable: &DexValue,
    ) -> Option<DexValue> {
        self.theme_obtain_styled_attributes_with_style_from_value(theme, 0, styleable)
    }

    // cite: frameworks-base Context.java#obtainStyledAttributes
    // cite: frameworks-base Resources.java#obtainStyledAttributes
    // cite: frameworks-base AttributeResolution.cpp#GetStyleBag, GetXmlStyleBag, ResolveAttrs
    pub(crate) fn obtain_attribute_set_styled_attributes(
        &self,
        receiver: &DexValue,
        attrs: &DexValue,
        styleable: &DexValue,
        def_style_attr: i32,
        def_style_res: i32,
        has_def_style_args: bool,
    ) -> Option<DexValue> {
        let theme =
            if value_class_descriptor(receiver) == Some("Landroid/content/res/Resources$Theme;") {
                receiver.clone()
            } else {
                self.ensure_context_theme(receiver)?
            };
        let base_typed_array = if has_def_style_args {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/content/res/TypedArray;:{}:{}:{}:{}",
                map_identity_key(attrs),
                map_identity_key(styleable),
                DexValue::Int(def_style_attr),
                DexValue::Int(def_style_res),
            )))
        } else {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/content/res/TypedArray;:{}:{}",
                map_identity_key(attrs),
                map_identity_key(styleable),
            )))
        };

        let xml_style_res_id = self.xml_attribute_set_style_resource_id(attrs, &theme);
        let default_style_res_id =
            self.resolve_default_style_resource_id(&theme, def_style_attr, def_style_res);

        let mut values = HashMap::new();
        if let Some(entries) = self.styleable_entries(styleable) {
            for (index, entry) in entries.iter().enumerate() {
                let Ok(index_i32) = i32::try_from(index) else {
                    continue;
                };
                match self.typed_array_xml_attribute_value(&base_typed_array, index_i32) {
                    Some(binary_xml::XmlValue::AttributeReference(attribute_id)) => {
                        let resolved = self.resolve_attribute_primitive_in_theme(
                            &theme,
                            resource_table::ResourcePrimitive::Attribute(attribute_id),
                        );
                        if let Some(resolved) = resolved {
                            values.insert(index_i32, resolved);
                        }
                        continue;
                    }
                    Some(_) => continue,
                    None => {}
                }
                let Some(attribute_id) = Self::styleable_attribute_resource_id(entry) else {
                    continue;
                };
                let resolved = xml_style_res_id
                    .and_then(|style_id| {
                        self.resolve_style_attribute(style_id, attribute_id, &mut HashSet::new())
                    })
                    .or_else(|| {
                        default_style_res_id.and_then(|style_id| {
                            self.resolve_style_attribute(
                                style_id,
                                attribute_id,
                                &mut HashSet::new(),
                            )
                        })
                    })
                    .or_else(|| self.resolve_theme_attribute(&theme, attribute_id))
                    .and_then(|value| self.resolve_attribute_primitive_in_theme(&theme, value));
                if let Some(resolved) = resolved {
                    values.insert(index_i32, resolved);
                }
            }
        }

        if values.is_empty() {
            return Some(base_typed_array);
        }

        let typed_array = if has_def_style_args {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/content/res/TypedArray;:{}:{}:{}:{}:{}",
                map_identity_key(attrs),
                map_identity_key(styleable),
                DexValue::Int(def_style_attr),
                DexValue::Int(def_style_res),
                map_identity_key(&theme),
            )))
        } else {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/content/res/TypedArray;:{}:{}:{}",
                map_identity_key(attrs),
                map_identity_key(styleable),
                map_identity_key(&theme),
            )))
        };
        let typed_array_key = map_identity_key(&typed_array);
        self.framework()
            .resources
            .borrow_mut()
            .typed_arrays
            .insert(typed_array_key, RuntimeTypedArray { values });

        Some(typed_array)
    }

    // cite: frameworks-base AttributeResolution.cpp#GetXmlStyleBag
    fn xml_attribute_set_style_resource_id(
        &self,
        attrs: &DexValue,
        theme: &DexValue,
    ) -> Option<u32> {
        if !dex_value_is_object_like(attrs) {
            return None;
        }
        let attrs_key = map_identity_key(attrs);
        let style_value = {
            let resources = self.framework().resources.borrow();
            let parser = resources.xml_parsers.get(&attrs_key)?;
            if parser.closed {
                return None;
            }
            let XmlParserPosition::Event(event_index) = parser.position else {
                return None;
            };
            let XmlEvent::Start(element) = parser.events.get(event_index)? else {
                return None;
            };
            element.attribute("style").map(|attr| attr.value.clone())
        }?;
        match style_value {
            binary_xml::XmlValue::Reference(id) if id != 0 => Some(id),
            binary_xml::XmlValue::AttributeReference(attr_id) if attr_id != 0 => {
                match self
                    .resolve_theme_attribute(theme, attr_id)
                    .and_then(|v| self.resolve_attribute_primitive_in_theme(theme, v))
                {
                    Some(resource_table::ResourcePrimitive::Reference(id)) if id != 0 => Some(id),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    // cite: frameworks-base AttributeResolution.cpp#GetStyleBag
    fn resolve_default_style_resource_id(
        &self,
        theme: &DexValue,
        def_style_attr: i32,
        def_style_res: i32,
    ) -> Option<u32> {
        if def_style_attr != 0 {
            if let Some(resource_table::ResourcePrimitive::Reference(id)) = self
                .resolve_theme_attribute(theme, def_style_attr as u32)
                .and_then(|v| self.resolve_attribute_primitive_in_theme(theme, v))
            {
                if id != 0 {
                    return Some(id);
                }
            }
        }
        if def_style_res != 0 {
            return Some(def_style_res as u32);
        }
        None
    }

    fn resolve_attribute_primitive_in_theme(
        &self,
        theme: &DexValue,
        mut value: resource_table::ResourcePrimitive,
    ) -> Option<resource_table::ResourcePrimitive> {
        let mut visited = HashSet::new();
        for _ in 0..20 {
            match value {
                resource_table::ResourcePrimitive::Attribute(attr_id) if attr_id != 0 => {
                    if !visited.insert(attr_id) {
                        return None;
                    }
                    value = self.resolve_theme_attribute(theme, attr_id)?;
                }
                other => return Some(other),
            }
        }
        None
    }

    fn theme_obtain_styled_attributes_with_style_from_value(
        &self,
        theme: &DexValue,
        style_resource_id: i32,
        styleable: &DexValue,
    ) -> Option<DexValue> {
        let typed_array = if style_resource_id == 0 {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/content/res/TypedArray;:{}",
                map_identity_key(styleable)
            )))
        } else {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/content/res/TypedArray;:{style_resource_id}:{}",
                map_identity_key(styleable)
            )))
        };
        let values =
            self.resolve_theme_styled_attribute_values(theme, style_resource_id, styleable);
        if !values.is_empty() {
            let typed_array_key = map_identity_key(&typed_array);
            self.framework()
                .resources
                .borrow_mut()
                .typed_arrays
                .insert(typed_array_key, RuntimeTypedArray { values });
        }

        Some(typed_array)
    }

    fn resolve_theme_styled_attribute_values(
        &self,
        theme: &DexValue,
        style_resource_id: i32,
        styleable: &DexValue,
    ) -> HashMap<i32, resource_table::ResourcePrimitive> {
        let mut values = HashMap::new();
        let Some(entries) = self.styleable_entries(styleable) else {
            return values;
        };

        for (index, value) in entries.iter().enumerate() {
            let Some(attribute_id) = Self::styleable_attribute_resource_id(value) else {
                continue;
            };
            let resolved = (style_resource_id != 0)
                .then(|| {
                    self.resolve_style_attribute(
                        style_resource_id as u32,
                        attribute_id,
                        &mut HashSet::new(),
                    )
                })
                .flatten()
                .or_else(|| self.resolve_theme_attribute(theme, attribute_id));
            let Some(resolved) = resolved else {
                continue;
            };
            let Ok(index) = i32::try_from(index) else {
                continue;
            };
            values.insert(index, resolved);
        }

        values
    }

    // cite: frameworks-base Resources.java#getString
    pub(crate) fn context_formatted_string_resource(
        &self,
        invocation: &DexInvocation,
        depth: usize,
    ) -> Result<Option<DexExecutionResult>> {
        if invocation.arguments.len() != 3 {
            return Ok(None);
        }
        let lookup = DexInvocation {
            kind: invocation.kind,
            range: invocation.range,
            method_index: invocation.method_index,
            argument_registers: invocation
                .argument_registers
                .iter()
                .take(2)
                .copied()
                .collect(),
            arguments: invocation.arguments[..2].iter().cloned().collect(),
        };
        let Some(raw) = self.context_string_resource(&lookup)? else {
            return Ok(None);
        };
        let formatted = self.format_java_string(None, &raw, &invocation.arguments[2], depth)?;
        Ok(Some(
            formatted.map_or_else(|thrown| thrown, DexExecutionResult::Value),
        ))
    }

    fn styleable_entries(&self, styleable: &DexValue) -> Option<Vec<DexValue>> {
        self.array_to_vec(styleable)
    }
}

// cite: frameworks-base ResourceTypes.h#ResTable_map
const ATTR_OTHER: u32 = 0x0100_0004;
// cite: frameworks-base ResourceTypes.h#ResTable_map
const ATTR_ONE: u32 = 0x0100_0006;

// cite: icu plurals.txt#locales
fn quantity_value(
    bag: &resource_table::ResourceBag,
    quantity: i32,
) -> Option<&resource_table::ResourcePrimitive> {
    let wanted = if quantity.unsigned_abs() == 1 {
        ATTR_ONE
    } else {
        ATTR_OTHER
    };
    [wanted, ATTR_OTHER]
        .iter()
        .find_map(|name| bag.entries.iter().find(|entry| entry.name == *name))
        .map(|entry| &entry.value)
}

#[cfg(test)]
mod quantity_tests {
    use super::*;
    use resource_table::{ResourceBag, ResourceBagEntry, ResourcePrimitive};

    #[test]
    fn a_plural_text_is_picked_by_number_and_falls_back_to_other() {
        let entry = |name, text: &str| ResourceBagEntry {
            name,
            value: ResourcePrimitive::String(text.to_owned()),
        };
        let mut bag = ResourceBag {
            parent: None,
            entries: vec![entry(ATTR_OTHER, "apps"), entry(ATTR_ONE, "app")],
        };
        let text = |value: &str| Some(ResourcePrimitive::String(value.to_owned()));
        assert_eq!(quantity_value(&bag, 1).cloned(), text("app"));
        assert_eq!(quantity_value(&bag, 0).cloned(), text("apps"));
        bag.entries.pop();
        assert_eq!(quantity_value(&bag, 1).cloned(), text("apps"));
    }
}

pub(crate) fn typed_array_index(invocation: &DexInvocation) -> Option<i32> {
    if invocation.arguments.len() != 2 {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {}
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => return None,
    }

    let DexValue::Int(index) = invocation.arguments[1] else {
        return None;
    };

    Some(index)
}

pub(crate) fn typed_array_reference_contains_key(typed_array_key: &str, nested_key: &str) -> bool {
    typed_array_key == nested_key
        || typed_array_key.contains(&format!(":{nested_key}:"))
        || typed_array_key.ends_with(&format!(":{nested_key}"))
}

fn resource_primitive_resource_id(value: &resource_table::ResourcePrimitive) -> Option<i32> {
    match value {
        resource_table::ResourcePrimitive::Reference(resource_id)
        | resource_table::ResourcePrimitive::Attribute(resource_id) => Some(*resource_id as i32),
        resource_table::ResourcePrimitive::String(_)
        | resource_table::ResourcePrimitive::Float(_)
        | resource_table::ResourcePrimitive::Dimension(_)
        | resource_table::ResourcePrimitive::Fraction(_)
        | resource_table::ResourcePrimitive::Integer(_)
        | resource_table::ResourcePrimitive::Hex(_)
        | resource_table::ResourcePrimitive::Boolean(_)
        | resource_table::ResourcePrimitive::Color(_)
        | resource_table::ResourcePrimitive::Array(_)
        | resource_table::ResourcePrimitive::Bag(_)
        | resource_table::ResourcePrimitive::Unknown { .. } => None,
    }
}

// cite: frameworks-base TypedValue.java#coerceToString
fn resource_primitive_coerce_to_string(
    value: &resource_table::ResourcePrimitive,
) -> Option<String> {
    match value {
        resource_table::ResourcePrimitive::String(value) => Some(value.clone()),
        resource_table::ResourcePrimitive::Reference(value) => Some(format!("@{value}")),
        resource_table::ResourcePrimitive::Attribute(value) => Some(format!("?{value}")),
        resource_table::ResourcePrimitive::Float(value) => {
            Some(java_float_to_string(f32::from_bits(*value)))
        }
        resource_table::ResourcePrimitive::Dimension(value) => {
            let unit = ["px", "dip", "sp", "pt", "in", "mm"].get((value & 0x0f) as usize)?;
            let text = java_float_to_string(android_complex_to_float(*value));
            Some(format!("{text}{unit}"))
        }
        resource_table::ResourcePrimitive::Fraction(value) => {
            let unit = ["%", "%p"].get((value & 0x0f) as usize)?;
            let text = java_float_to_string(android_complex_to_float(*value) * 100.0);
            Some(format!("{text}{unit}"))
        }
        resource_table::ResourcePrimitive::Integer(value) => Some(value.to_string()),
        resource_table::ResourcePrimitive::Hex(value) => Some(format!("0x{value:x}")),
        resource_table::ResourcePrimitive::Boolean(value) => Some(value.to_string()),
        resource_table::ResourcePrimitive::Color(value) => Some(format!("#{value:x}")),
        resource_table::ResourcePrimitive::Unknown { data_type, data }
            if (0x10..=0x1f).contains(data_type) =>
        {
            Some((*data as i32).to_string())
        }
        resource_table::ResourcePrimitive::Array(_)
        | resource_table::ResourcePrimitive::Bag(_)
        | resource_table::ResourcePrimitive::Unknown { .. } => None,
    }
}

fn resource_primitive_int(value: &resource_table::ResourcePrimitive) -> Option<i32> {
    match value {
        resource_table::ResourcePrimitive::String(value) => xml_string_int(value),
        value => resource_primitive_raw_int(value),
    }
}

fn resource_primitive_raw_int(value: &resource_table::ResourcePrimitive) -> Option<i32> {
    match value {
        resource_table::ResourcePrimitive::Integer(value) => Some(*value),
        resource_table::ResourcePrimitive::Hex(value)
        | resource_table::ResourcePrimitive::Color(value) => Some(*value as i32),
        resource_table::ResourcePrimitive::Boolean(value) => Some(if *value { -1 } else { 0 }),
        resource_table::ResourcePrimitive::Reference(_)
        | resource_table::ResourcePrimitive::Attribute(_)
        | resource_table::ResourcePrimitive::String(_)
        | resource_table::ResourcePrimitive::Float(_)
        | resource_table::ResourcePrimitive::Dimension(_)
        | resource_table::ResourcePrimitive::Fraction(_)
        | resource_table::ResourcePrimitive::Array(_)
        | resource_table::ResourcePrimitive::Bag(_)
        | resource_table::ResourcePrimitive::Unknown { .. } => None,
    }
}

fn resource_primitive_integer_family_data(
    value: &resource_table::ResourcePrimitive,
) -> Option<u32> {
    match value {
        resource_table::ResourcePrimitive::Integer(value) => Some(*value as u32),
        resource_table::ResourcePrimitive::Hex(value)
        | resource_table::ResourcePrimitive::Color(value) => Some(*value),
        resource_table::ResourcePrimitive::Boolean(value) => {
            Some(if *value { u32::MAX } else { 0 })
        }
        resource_table::ResourcePrimitive::Unknown { data_type, data }
            if (0x10..=0x1f).contains(data_type) =>
        {
            Some(*data)
        }
        resource_table::ResourcePrimitive::Reference(_)
        | resource_table::ResourcePrimitive::Attribute(_)
        | resource_table::ResourcePrimitive::String(_)
        | resource_table::ResourcePrimitive::Float(_)
        | resource_table::ResourcePrimitive::Dimension(_)
        | resource_table::ResourcePrimitive::Fraction(_)
        | resource_table::ResourcePrimitive::Array(_)
        | resource_table::ResourcePrimitive::Bag(_)
        | resource_table::ResourcePrimitive::Unknown { .. } => None,
    }
}

fn resource_primitive_float(value: &resource_table::ResourcePrimitive) -> Option<f32> {
    match value {
        resource_table::ResourcePrimitive::Float(value) => Some(f32::from_bits(*value)),
        resource_table::ResourcePrimitive::Dimension(value)
        | resource_table::ResourcePrimitive::Fraction(value) => {
            Some(android_complex_dimension_to_px_float(*value))
        }
        resource_table::ResourcePrimitive::Integer(value) => Some(*value as f32),
        resource_table::ResourcePrimitive::Hex(value) => Some(*value as f32),
        resource_table::ResourcePrimitive::String(value) => value.parse().ok(),
        resource_table::ResourcePrimitive::Reference(_)
        | resource_table::ResourcePrimitive::Attribute(_)
        | resource_table::ResourcePrimitive::Boolean(_)
        | resource_table::ResourcePrimitive::Color(_)
        | resource_table::ResourcePrimitive::Array(_)
        | resource_table::ResourcePrimitive::Bag(_)
        | resource_table::ResourcePrimitive::Unknown { .. } => None,
    }
}

pub(crate) fn typed_array_index_and_default_int(invocation: &DexInvocation) -> Option<(i32, i32)> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {}
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => return None,
    }

    let DexValue::Int(index) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Int(default_value) = invocation.arguments[2] else {
        return None;
    };

    Some((index, default_value))
}

fn typed_array_index_and_default_float(invocation: &DexInvocation) -> Option<(i32, f32)> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {}
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => return None,
    }

    let DexValue::Int(index) = invocation.arguments[1] else {
        return None;
    };
    let default_value = dex_float_value(&invocation.arguments[2])?;

    Some((index, default_value))
}

fn dex_float_value(value: &DexValue) -> Option<f32> {
    match value {
        DexValue::Float(value) => Some(*value),
        DexValue::Int(value) => Some(f32::from_bits(*value as u32)),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Long(_)
        | DexValue::String(_)
        | DexValue::Object(_)
        | DexValue::Reference(_) => None,
    }
}

pub(crate) fn xml_value_resource_id(value: &binary_xml::XmlValue) -> Option<i32> {
    match value {
        binary_xml::XmlValue::Reference(0) => None,
        binary_xml::XmlValue::Reference(resource_id) | binary_xml::XmlValue::Hex(resource_id) => {
            i32::try_from(*resource_id).ok()
        }
        binary_xml::XmlValue::Integer(resource_id) => Some(*resource_id),
        binary_xml::XmlValue::Null
        | binary_xml::XmlValue::String(_)
        | binary_xml::XmlValue::Boolean(_)
        | binary_xml::XmlValue::AttributeReference(_)
        | binary_xml::XmlValue::Float(_)
        | binary_xml::XmlValue::Dimension(_)
        | binary_xml::XmlValue::Fraction(_)
        | binary_xml::XmlValue::Color(_)
        | binary_xml::XmlValue::Unknown { .. } => None,
    }
}

fn xml_value_float(value: &binary_xml::XmlValue) -> Option<f32> {
    match value {
        binary_xml::XmlValue::Float(value) => Some(f32::from_bits(*value)),
        binary_xml::XmlValue::Dimension(value) => {
            Some(android_complex_dimension_to_px_float(*value))
        }
        binary_xml::XmlValue::Integer(value) => Some(*value as f32),
        binary_xml::XmlValue::Hex(value) => Some(*value as f32),
        binary_xml::XmlValue::String(value) => value.parse().ok(),
        binary_xml::XmlValue::Null
        | binary_xml::XmlValue::Boolean(_)
        | binary_xml::XmlValue::Reference(_)
        | binary_xml::XmlValue::AttributeReference(_)
        | binary_xml::XmlValue::Fraction(_)
        | binary_xml::XmlValue::Color(_)
        | binary_xml::XmlValue::Unknown { .. } => None,
    }
}

// cite: frameworks-base TypedArray.java#getInt
fn xml_value_int(value: &binary_xml::XmlValue) -> Option<i32> {
    match value {
        binary_xml::XmlValue::String(value) => xml_string_int(value),
        value => xml_value_raw_int(value),
    }
}

fn xml_value_raw_int(value: &binary_xml::XmlValue) -> Option<i32> {
    match value {
        binary_xml::XmlValue::Integer(value) => Some(*value),
        binary_xml::XmlValue::Hex(value) | binary_xml::XmlValue::Color(value) => {
            Some(*value as i32)
        }
        binary_xml::XmlValue::Boolean(value) => Some(if *value { -1 } else { 0 }),
        binary_xml::XmlValue::Null
        | binary_xml::XmlValue::String(_)
        | binary_xml::XmlValue::Reference(_)
        | binary_xml::XmlValue::AttributeReference(_)
        | binary_xml::XmlValue::Float(_)
        | binary_xml::XmlValue::Dimension(_)
        | binary_xml::XmlValue::Fraction(_)
        | binary_xml::XmlValue::Unknown { .. } => None,
    }
}

// cite: frameworks-base XmlUtils.java#convertValueToInt
fn xml_string_int(value: &str) -> Option<i32> {
    if value.is_empty() {
        return None;
    }

    let (sign, value) = value
        .strip_prefix('-')
        .map_or((1, value), |value| (-1, value));
    if value.is_empty() {
        return None;
    }

    let (radix, digits) = if value == "0" {
        return Some(0);
    } else if let Some(value) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        (16, value)
    } else if let Some(value) = value.strip_prefix('0') {
        (8, value)
    } else if let Some(value) = value.strip_prefix('#') {
        (16, value)
    } else {
        (10, value)
    };
    let value = i32::from_str_radix(digits, radix).ok()?;

    value.checked_mul(sign)
}

// cite: frameworks-base public-final.xml#theme, label, icon
fn android_framework_attr_name(resource_id: u32) -> Option<&'static str> {
    const FIRST_ATTRIBUTE_ID: u32 = 0x0101_0000;
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        include_str!("framework_attribute_names.txt")
            .lines()
            .collect()
    });
    let index = resource_id.checked_sub(FIRST_ATTRIBUTE_ID)?;
    names
        .get(index as usize)
        .copied()
        .filter(|name| !name.is_empty())
}

fn typed_array_get_value_arguments(invocation: &DexInvocation) -> Option<(i32, &DexValue)> {
    if invocation.arguments.len() != 3 {
        return None;
    }

    match &invocation.arguments[0] {
        DexValue::Object(_) | DexValue::Reference(_) => {}
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => return None,
    }

    let DexValue::Int(index) = invocation.arguments[1] else {
        return None;
    };

    match &invocation.arguments[2] {
        DexValue::Object(_) | DexValue::Reference(_) => Some((index, &invocation.arguments[2])),
        DexValue::Uninitialized
        | DexValue::Null
        | DexValue::Int(_)
        | DexValue::Long(_)
        | DexValue::Float(_)
        | DexValue::String(_) => None,
    }
}

struct RuntimeTypedValue {
    value_type: i32,
    data: i32,
    string: Option<DexValue>,
}

fn typed_value_from_resource_primitive(
    value: resource_table::ResourcePrimitive,
) -> Option<RuntimeTypedValue> {
    match value {
        resource_table::ResourcePrimitive::String(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_STRING,
            data: 0,
            string: Some(DexValue::String(std::rc::Rc::from(value))),
        }),
        resource_table::ResourcePrimitive::Reference(resource_id) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_REFERENCE,
            data: resource_id as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Attribute(resource_id) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_ATTRIBUTE,
            data: resource_id as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Float(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_FLOAT,
            data: value as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Dimension(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_DIMENSION,
            data: value as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Fraction(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_FRACTION,
            data: value as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Integer(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_DEC,
            data: value,
            string: None,
        }),
        resource_table::ResourcePrimitive::Hex(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_HEX,
            data: value as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Boolean(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_BOOLEAN,
            data: if value { -1 } else { 0 },
            string: None,
        }),
        resource_table::ResourcePrimitive::Color(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_COLOR_ARGB8,
            data: value as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Unknown { data_type, data } => Some(RuntimeTypedValue {
            value_type: i32::from(data_type),
            data: data as i32,
            string: None,
        }),
        resource_table::ResourcePrimitive::Array(_) | resource_table::ResourcePrimitive::Bag(_) => {
            None
        }
    }
}

// cite: frameworks-base ResourcesImpl.java#getValue
fn android_framework_typed_value_resource(
    resource_id: u32,
) -> Option<resource_table::ResourcePrimitive> {
    android_framework::color_resource(resource_id)
        .map(resource_table::ResourcePrimitive::Color)
        .or_else(|| {
            android_framework::framework_drawable_resource_path(resource_id)
                .or_else(|| android_framework::string_resource(resource_id))
                .map(|text| resource_table::ResourcePrimitive::String(text.to_owned()))
        })
}

fn xml_value_primitive(value: &binary_xml::XmlValue) -> Option<resource_table::ResourcePrimitive> {
    match value {
        binary_xml::XmlValue::Reference(id) => {
            Some(resource_table::ResourcePrimitive::Reference(*id))
        }
        binary_xml::XmlValue::AttributeReference(id) => {
            Some(resource_table::ResourcePrimitive::Attribute(*id))
        }
        binary_xml::XmlValue::Color(color) | binary_xml::XmlValue::Hex(color) => {
            Some(resource_table::ResourcePrimitive::Color(*color))
        }
        _ => None,
    }
}

fn android_framework_color_resource(resource_id: u32) -> Option<resource_table::ResourcePrimitive> {
    android_framework::color_resource(resource_id).map(resource_table::ResourcePrimitive::Color)
}

fn invalid_resource_id_error(resource_kind: &str, resource_id: i32) -> FenestraError {
    FenestraError::new(format!(
        "{resource_kind} resource ID must be positive\nresource id: {resource_id}"
    ))
}

pub(crate) fn resource_type_error(resource_kind: &str, resource_id: u32) -> FenestraError {
    FenestraError::new(format!(
        "resource 0x{resource_id:08x} is missing or is not a {resource_kind}"
    ))
}

fn unresolved_terminal_reference_error(resource_id: u32, target_id: u32) -> FenestraError {
    FenestraError::new(format!(
        "resource 0x{resource_id:08x} retained unresolved reference 0x{target_id:08x}"
    ))
}

fn typed_value_from_xml_value(value: binary_xml::XmlValue) -> Option<RuntimeTypedValue> {
    match value {
        binary_xml::XmlValue::String(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_STRING,
            data: 0,
            string: Some(DexValue::String(std::rc::Rc::from(value))),
        }),
        binary_xml::XmlValue::Reference(resource_id) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_REFERENCE,
            data: resource_id as i32,
            string: None,
        }),
        binary_xml::XmlValue::AttributeReference(resource_id) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_ATTRIBUTE,
            data: resource_id as i32,
            string: None,
        }),
        binary_xml::XmlValue::Float(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_FLOAT,
            data: value as i32,
            string: None,
        }),
        binary_xml::XmlValue::Dimension(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_DIMENSION,
            data: value as i32,
            string: None,
        }),
        binary_xml::XmlValue::Fraction(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_FRACTION,
            data: value as i32,
            string: None,
        }),
        binary_xml::XmlValue::Integer(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_DEC,
            data: value,
            string: None,
        }),
        binary_xml::XmlValue::Hex(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_HEX,
            data: value as i32,
            string: None,
        }),
        binary_xml::XmlValue::Boolean(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_BOOLEAN,
            data: if value { -1 } else { 0 },
            string: None,
        }),
        binary_xml::XmlValue::Color(value) => Some(RuntimeTypedValue {
            value_type: TYPED_VALUE_TYPE_INT_COLOR_ARGB8,
            data: value as i32,
            string: None,
        }),
        binary_xml::XmlValue::Unknown {
            data_type, data, ..
        } => Some(RuntimeTypedValue {
            value_type: i32::from(data_type),
            data: data as i32,
            string: None,
        }),
        binary_xml::XmlValue::Null => None,
    }
}

fn xml_typed_value_resource_id(value: &binary_xml::XmlValue) -> i32 {
    match value {
        binary_xml::XmlValue::Reference(resource_id)
        | binary_xml::XmlValue::AttributeReference(resource_id) => *resource_id as i32,
        binary_xml::XmlValue::Null
        | binary_xml::XmlValue::String(_)
        | binary_xml::XmlValue::Boolean(_)
        | binary_xml::XmlValue::Integer(_)
        | binary_xml::XmlValue::Hex(_)
        | binary_xml::XmlValue::Float(_)
        | binary_xml::XmlValue::Dimension(_)
        | binary_xml::XmlValue::Fraction(_)
        | binary_xml::XmlValue::Color(_)
        | binary_xml::XmlValue::Unknown { .. } => 0,
    }
}

pub(crate) fn typed_value_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/util/TypedValue;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

fn typed_value_char_sequence_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/util/TypedValue;".to_owned(),
        type_descriptor: "Ljava/lang/CharSequence;".to_owned(),
        name: name.to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn context_get_theme(&self, invocation: Option<&DexInvocation>) -> Option<DexValue> {
        let context = invocation
            .and_then(|invocation| invocation.arguments.first().cloned())
            .unwrap_or_else(|| self.active_context_value());

        self.ensure_context_theme(&context)
    }

    // cite: frameworks-base ActivityThread.java#performLaunchActivity, getThemeResource
    pub(crate) fn apply_manifest_activity_theme(
        &self,
        class_descriptor: &str,
        receiver: &DexValue,
    ) {
        let theme_resource_id = self
            .activity_theme(class_descriptor)
            .or(self.application_theme());
        let Some(theme_resource_id) = theme_resource_id else {
            return;
        };
        if theme_resource_id == 0 {
            return;
        }
        if self
            .read_stored_instance_field(receiver, &context_theme_wrapper_theme_resource_field())
            .is_some()
        {
            return;
        }

        self.write_stored_instance_field(
            receiver,
            &context_theme_wrapper_theme_resource_field(),
            DexValue::Int(theme_resource_id as i32),
        );
    }

    pub(crate) fn activity_set_theme(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(style_resource_id) = invocation.arguments[1] else {
            return None;
        };

        let theme = context_theme_reference(&invocation.arguments[0])?;
        let theme_key = map_identity_key(&theme);
        let theme_exists = self
            .framework()
            .resources
            .borrow()
            .themes
            .contains_key(&theme_key);
        self.framework().app.borrow_mut().decor_action_bar = None;
        self.write_stored_instance_field(
            &invocation.arguments[0],
            &context_theme_wrapper_theme_resource_field(),
            DexValue::Int(style_resource_id),
        );
        let theme = self.ensure_context_theme(&invocation.arguments[0])?;
        if theme_exists {
            return self.apply_style_to_theme(&theme, style_resource_id as u32, true);
        }

        Some(())
    }

    pub(crate) fn theme_resolve_attribute(
        &self,
        invocation: &DexInvocation,
    ) -> Result<Option<i32>> {
        if invocation.arguments.len() != 4 {
            return Ok(None);
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return Ok(None);
        }
        let DexValue::Int(attribute_id) = invocation.arguments[1] else {
            return Ok(None);
        };
        if !dex_value_is_object_like(&invocation.arguments[2]) {
            return Ok(None);
        }
        let DexValue::Int(resolve_references) = invocation.arguments[3] else {
            return Ok(None);
        };

        let Some(value) =
            self.resolve_theme_attribute(&invocation.arguments[0], attribute_id as u32)
        else {
            return Ok(Some(0));
        };
        let Some(()) = self.write_resolved_theme_attribute(
            &invocation.arguments[0],
            &invocation.arguments[2],
            attribute_id as u32,
            value,
            resolve_references != 0,
        )?
        else {
            return Ok(None);
        };

        Ok(Some(1))
    }

    pub(crate) fn theme_apply_style(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 {
            return None;
        }

        if !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(style_resource_id) = invocation.arguments[1] else {
            return None;
        };
        let DexValue::Int(force) = invocation.arguments[2] else {
            return None;
        };

        self.apply_style_to_theme(
            &invocation.arguments[0],
            style_resource_id as u32,
            force != 0,
        )
    }

    // cite: frameworks-base Resources.java#newTheme
    pub(crate) fn resources_new_theme(&self) -> DexValue {
        let theme = self.allocate_object("Landroid/content/res/Resources$Theme;".to_owned());
        let theme_key = map_identity_key(&theme);
        self.framework()
            .resources
            .borrow_mut()
            .themes
            .insert(theme_key, RuntimeTheme::default());
        theme
    }

    // cite: frameworks-base Resources.java#setTo
    pub(crate) fn theme_set_to(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2
            || !dex_value_is_object_like(&invocation.arguments[0])
            || !dex_value_is_object_like(&invocation.arguments[1])
        {
            return None;
        }
        let target_key = map_identity_key(&invocation.arguments[0]);
        let source_key = map_identity_key(&invocation.arguments[1]);
        let mut resources = self.framework().resources.borrow_mut();
        let source_state = resources
            .themes
            .get(&source_key)
            .cloned()
            .unwrap_or_default();
        resources.themes.insert(target_key, source_state);
        Some(())
    }

    pub(crate) fn context_theme_style_snapshot(&self, context: &DexValue) -> Vec<DexThemeStyle> {
        let Some(theme) = self.ensure_context_theme(context) else {
            return Vec::new();
        };
        let theme_key = map_identity_key(&theme);

        self.framework()
            .resources
            .borrow()
            .themes
            .get(&theme_key)
            .map(|theme| {
                theme
                    .styles
                    .iter()
                    .map(|style| DexThemeStyle {
                        resource_id: style.resource_id,
                        force: style.force,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn ensure_context_theme(&self, context: &DexValue) -> Option<DexValue> {
        if !dex_value_is_object_like(context) {
            return None;
        }

        let theme = context_theme_reference(context)?;
        let theme_key = map_identity_key(&theme);
        if self
            .framework()
            .resources
            .borrow()
            .themes
            .contains_key(&theme_key)
        {
            return Some(theme);
        }

        let mut theme_state = RuntimeTheme::default();
        if let Some(base_context) =
            self.read_stored_instance_field(context, &context_wrapper_base_field())
        {
            if map_identity_key(&base_context) != map_identity_key(context) {
                if let Some(base_theme) = self.ensure_context_theme(&base_context) {
                    let base_theme_key = map_identity_key(&base_theme);
                    if let Some(base_state) = self
                        .framework()
                        .resources
                        .borrow()
                        .themes
                        .get(&base_theme_key)
                        .cloned()
                    {
                        theme_state.styles.extend(base_state.styles);
                    }
                }
            }
        }

        if let Some(DexValue::Int(style_resource_id)) =
            self.read_stored_instance_field(context, &context_theme_wrapper_theme_resource_field())
        {
            if style_resource_id > 0 {
                theme_state.styles.push(RuntimeThemeStyle {
                    resource_id: style_resource_id as u32,
                    force: true,
                });
            }
        }

        self.framework()
            .resources
            .borrow_mut()
            .themes
            .insert(theme_key, theme_state);

        Some(theme)
    }

    fn apply_style_to_theme(
        &self,
        theme: &DexValue,
        style_resource_id: u32,
        force: bool,
    ) -> Option<()> {
        if !dex_value_is_object_like(theme) {
            return None;
        }

        let theme_key = map_identity_key(theme);
        self.framework()
            .resources
            .borrow_mut()
            .themes
            .entry(theme_key)
            .or_default()
            .styles
            .push(RuntimeThemeStyle {
                resource_id: style_resource_id,
                force,
            });

        Some(())
    }

    // cite: frameworks-base TextView.java#TextView, readTextAppearance
    pub(crate) fn xml_text_view_text_colors(
        &self,
        element: &binary_xml::XmlStartElement,
        descriptor: &str,
    ) -> Result<Option<DexValue>> {
        const TEXT_APPEARANCE: u32 = 0x0101_0034;
        const TEXT_COLOR: u32 = 0x0101_0098;
        let Some(theme) = self
            .active_activity_receiver()
            .and_then(|context| self.ensure_context_theme(&context))
        else {
            return Ok(None);
        };
        let style = element
            .attribute("style")
            .and_then(|attribute| self.xml_value_reference(&theme, &attribute.value));
        let def_style_attr = if self.descriptor_matches_type(descriptor, "Landroid/widget/Button;")
        {
            0x0101_0048
        } else if self.descriptor_matches_type(descriptor, "Landroid/widget/EditText;") {
            0x0101_006e
        } else {
            0x0101_0084
        };
        let default_style = self.resolve_default_style_resource_id(&theme, def_style_attr, 0);
        let from_styles = |attribute_id| {
            style.into_iter().chain(default_style).find_map(|style_id| {
                self.resolve_style_attribute(style_id, attribute_id, &mut HashSet::new())
            })
        };
        let direct = element
            .attribute("textColor")
            .and_then(|attribute| xml_value_primitive(&attribute.value))
            .or_else(|| from_styles(TEXT_COLOR));
        if let Some(color) = direct {
            return self.color_state_list_from_primitive(&theme, color);
        }
        let appearance = element
            .attribute("textAppearance")
            .and_then(|attribute| xml_value_primitive(&attribute.value))
            .or_else(|| from_styles(TEXT_APPEARANCE))
            .and_then(|value| self.resolve_attribute_primitive_in_theme(&theme, value));
        match appearance {
            Some(resource_table::ResourcePrimitive::Reference(style_id)) => {
                self.style_text_colors_in_theme(&theme, style_id)
            }
            _ => Ok(None),
        }
    }

    // cite: frameworks-base TextView.java#setTextAppearance, readTextAppearance
    pub(crate) fn text_appearance_text_colors(&self, style_id: u32) -> Result<Option<DexValue>> {
        let Some(theme) = self
            .active_activity_receiver()
            .and_then(|context| self.ensure_context_theme(&context))
        else {
            return Ok(None);
        };
        self.style_text_colors_in_theme(&theme, style_id)
    }

    fn style_text_colors_in_theme(
        &self,
        theme: &DexValue,
        style_id: u32,
    ) -> Result<Option<DexValue>> {
        match self.resolve_style_attribute(style_id, 0x0101_0098, &mut HashSet::new()) {
            Some(color) => self.color_state_list_from_primitive(theme, color),
            None => Ok(None),
        }
    }

    fn xml_value_reference(&self, theme: &DexValue, value: &binary_xml::XmlValue) -> Option<u32> {
        match self.resolve_attribute_primitive_in_theme(theme, xml_value_primitive(value)?)? {
            resource_table::ResourcePrimitive::Reference(id) if id != 0 => Some(id),
            _ => None,
        }
    }

    // cite: frameworks-base TypedArray.java#getColorStateList
    fn color_state_list_from_primitive(
        &self,
        theme: &DexValue,
        value: resource_table::ResourcePrimitive,
    ) -> Result<Option<DexValue>> {
        let mut value = match self.resolve_attribute_primitive_in_theme(theme, value.clone()) {
            Some(resolved) => resolved,
            None => {
                let resource_table::ResourcePrimitive::Attribute(attribute_id) = value else {
                    return Ok(None);
                };
                match self.framework_theme_color(theme, attribute_id)? {
                    Some(color) => resource_table::ResourcePrimitive::Color(color),
                    None => return Ok(None),
                }
            }
        };
        if let resource_table::ResourcePrimitive::Reference(resource_id) = value {
            let Some(resolved) = self.resolve_resource_primitive_references(
                resource_id,
                Some(android_framework_color_resource),
            )?
            else {
                return Ok(None);
            };
            value = resolved;
        }
        let color = match value {
            resource_table::ResourcePrimitive::String(path) if path.ends_with(".xml") => {
                return self.inflate_color_state_list_xml(&path, Some(theme), 0);
            }
            resource_table::ResourcePrimitive::Color(color)
            | resource_table::ResourcePrimitive::Hex(color) => color,
            _ => return Ok(None),
        };
        let color_state_list =
            self.allocate_object("Landroid/content/res/ColorStateList;".to_owned());
        Ok(self
            .write_stored_instance_field(
                &color_state_list,
                &color_state_list_default_color_field(),
                DexValue::Int(color as i32),
            )
            .then_some(color_state_list))
    }

    // cite: frameworks-base AssetManager2.cpp#Theme::ApplyStyle
    // cite: frameworks-base themes_material.xml#textColorPrimary, textColorSecondary
    fn framework_theme_color(&self, theme: &DexValue, attribute_id: u32) -> Result<Option<u32>> {
        let styles = self
            .framework()
            .resources
            .borrow()
            .themes
            .get(&map_identity_key(theme))
            .map(|theme| theme.styles.clone())
            .unwrap_or_default();
        let mut resolved = None;
        for style in styles {
            if resolved.is_some() && !style.force {
                continue;
            }
            let mut current = Some(style.resource_id);
            let mut visited = HashSet::new();
            while let Some(style_id) = current.filter(|id| visited.insert(*id)) {
                if let Some(color) =
                    android_framework::framework_theme_color_attribute(style_id, attribute_id)
                {
                    resolved = Some(color);
                    break;
                }
                current = match self
                    .resolve_resource_value(style_id)?
                    .map(|entry| entry.value)
                {
                    Some(resource_table::ResourcePrimitive::Bag(bag)) => bag.parent,
                    _ => None,
                };
            }
        }
        Ok(resolved)
    }

    pub(crate) fn resolve_theme_attribute(
        &self,
        theme: &DexValue,
        attribute_id: u32,
    ) -> Option<resource_table::ResourcePrimitive> {
        let theme_key = map_identity_key(theme);
        let styles = self
            .framework()
            .resources
            .borrow()
            .themes
            .get(&theme_key)
            .map(|theme| theme.styles.clone())
            .unwrap_or_default();
        let mut resolved = None;

        for style in styles {
            let value =
                self.resolve_style_attribute(style.resource_id, attribute_id, &mut HashSet::new());
            if let Some(value) = value {
                if style.force || resolved.is_none() {
                    resolved = Some(value);
                }
            }
        }

        resolved
    }

    fn resolve_style_attribute(
        &self,
        style_resource_id: u32,
        attribute_id: u32,
        visited: &mut HashSet<u32>,
    ) -> Option<resource_table::ResourcePrimitive> {
        if !visited.insert(style_resource_id) {
            return None;
        }

        let resource = self
            .resolve_resource_value(style_resource_id)
            .ok()
            .flatten()?;
        let resource_table::ResourcePrimitive::Bag(bag) = resource.value else {
            return None;
        };

        let mut resolved = bag
            .parent
            .and_then(|parent| self.resolve_style_attribute(parent, attribute_id, visited));
        for entry in bag.entries {
            if entry.name == attribute_id {
                resolved = Some(entry.value);
            }
        }

        resolved
    }

    fn write_resolved_theme_attribute(
        &self,
        theme: &DexValue,
        out_value: &DexValue,
        attribute_id: u32,
        value: resource_table::ResourcePrimitive,
        resolve_references: bool,
    ) -> Result<Option<()>> {
        self.write_resolved_theme_attribute_inner(
            theme,
            out_value,
            attribute_id,
            value,
            resolve_references,
            &mut HashSet::new(),
        )
    }

    fn write_resolved_theme_attribute_inner(
        &self,
        theme: &DexValue,
        out_value: &DexValue,
        attribute_id: u32,
        value: resource_table::ResourcePrimitive,
        resolve_references: bool,
        visited: &mut HashSet<u32>,
    ) -> Result<Option<()>> {
        if !visited.insert(attribute_id) {
            return Ok(None);
        }

        let (resource_id, value) = match value {
            resource_table::ResourcePrimitive::Reference(resource_id) if resolve_references => {
                let (resource_id, typed_value) = self
                    .typed_value_from_resource_reference(resource_id)?
                    .ok_or_else(|| resource_type_error("typed value", resource_id))?;
                return Ok(self.write_runtime_typed_value(
                    out_value,
                    resource_id as i32,
                    typed_value,
                ));
            }
            resource_table::ResourcePrimitive::Attribute(next_attribute_id)
                if resolve_references =>
            {
                let Some(value) = self.resolve_theme_attribute(theme, next_attribute_id) else {
                    return Ok(None);
                };
                return self.write_resolved_theme_attribute_inner(
                    theme,
                    out_value,
                    next_attribute_id,
                    value,
                    true,
                    visited,
                );
            }
            value => (attribute_id, value),
        };

        Ok(self.write_typed_value(out_value, resource_id as i32, value))
    }
}

fn context_theme_reference(context: &DexValue) -> Option<DexValue> {
    if !dex_value_is_object_like(context) {
        return None;
    }

    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/content/res/Resources$Theme;:{}",
        map_identity_key(context)
    ))))
}

fn context_wrapper_base_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/ContextWrapper;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mBase".to_owned(),
    }
}

fn context_theme_wrapper_theme_resource_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/view/ContextThemeWrapper;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mThemeResource".to_owned(),
    }
}

pub(crate) const CONFIGURATION_FIELD_SIGNATURE_PREFIX: &str =
    "Landroid/content/res/Configuration;.";
const CONFIG_MCC: i32 = 0x0001;
const CONFIG_MNC: i32 = 0x0002;
const CONFIG_LOCALE: i32 = 0x0004;
const CONFIG_TOUCHSCREEN: i32 = 0x0008;
const CONFIG_KEYBOARD: i32 = 0x0010;
const CONFIG_KEYBOARD_HIDDEN: i32 = 0x0020;
const CONFIG_NAVIGATION: i32 = 0x0040;
const CONFIG_ORIENTATION: i32 = 0x0080;
const CONFIG_SCREEN_LAYOUT: i32 = 0x0100;
const CONFIG_UI_MODE: i32 = 0x0200;
const CONFIG_SCREEN_SIZE: i32 = 0x0400;
const CONFIG_SMALLEST_SCREEN_SIZE: i32 = 0x0800;
const CONFIG_DENSITY: i32 = 0x1000;
const CONFIG_LAYOUT_DIRECTION: i32 = 0x2000;
const CONFIG_COLOR_MODE: i32 = 0x4000;
const CONFIG_FONT_SCALE: i32 = 0x4000_0000;

fn configuration_field_name(field_signature: &str) -> Option<&str> {
    let field = field_signature.strip_prefix(CONFIGURATION_FIELD_SIGNATURE_PREFIX)?;
    let (name, _type_descriptor) = field.split_once(':')?;

    Some(name)
}

fn configuration_change_mask(field_signature: &str) -> i32 {
    match configuration_field_name(field_signature) {
        Some("fontScale") => CONFIG_FONT_SCALE,
        Some("mcc") => CONFIG_MCC,
        Some("mnc") => CONFIG_MNC,
        Some("locale" | "mLocaleList") => CONFIG_LOCALE | CONFIG_LAYOUT_DIRECTION,
        Some("touchscreen") => CONFIG_TOUCHSCREEN,
        Some("keyboard") => CONFIG_KEYBOARD,
        Some("keyboardHidden" | "hardKeyboardHidden") => CONFIG_KEYBOARD_HIDDEN,
        Some("navigation" | "navigationHidden") => CONFIG_NAVIGATION,
        Some("orientation") => CONFIG_ORIENTATION,
        Some("screenLayout") => CONFIG_SCREEN_LAYOUT | CONFIG_LAYOUT_DIRECTION,
        Some("colorMode") => CONFIG_COLOR_MODE,
        Some("uiMode") => CONFIG_UI_MODE,
        Some(
            "screenWidthDp" | "screenHeightDp" | "compatScreenWidthDp" | "compatScreenHeightDp",
        ) => CONFIG_SCREEN_SIZE,
        Some("smallestScreenWidthDp" | "compatSmallestScreenWidthDp") => {
            CONFIG_SMALLEST_SCREEN_SIZE
        }
        Some("densityDpi") => CONFIG_DENSITY,
        Some("seq" | "assetsSeq" | "windowConfiguration") => 0,
        Some(_) | None => 0,
    }
}

fn configuration_font_scale_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/res/Configuration;".to_owned(),
        type_descriptor: "F".to_owned(),
        name: "fontScale".to_owned(),
    }
}

fn configuration_ui_mode_field() -> DexFieldId {
    configuration_int_field("uiMode")
}

pub(crate) fn configuration_int_field(name: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/content/res/Configuration;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: name.to_owned(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn context_system_service_for_name(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        context_system_service(invocation)
    }

    pub(crate) fn context_system_service_for_class(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        context_system_service_by_class(invocation)
    }
}
