use crate::framework::{FrameworkFieldContext, FrameworkRegistry, StaticFieldValue};

use super::*;

#[cfg(test)]
pub(in crate::dex_run) fn bootstrap_instance_field(field: &DexFieldId) -> Option<DexValue> {
    let system_metrics =
        DexValue::Reference(std::rc::Rc::from("Landroid/util/DisplayMetrics;.bootstrap"));
    bootstrap_instance_field_with_display_size(&system_metrics, field, DisplaySize::default())
}

pub(in crate::dex_run) fn bootstrap_instance_field_with_display_size(
    object: &DexValue,
    field: &DexFieldId,
    display_size: DisplaySize,
) -> Option<DexValue> {
    if let Some(spec) = FrameworkRegistry::global().instance_field(
        field.class_descriptor.as_str(),
        field.name.as_str(),
        field.type_descriptor.as_str(),
    ) {
        let context = FrameworkFieldContext::new(display_size);
        return (spec.default)(&context, object);
    }

    if field.class_descriptor == "Landroidx/activity/ComponentActivity;"
        && field.name == "mSavedStateRegistryController"
        && field.type_descriptor == "Landroidx/savedstate/SavedStateRegistryController;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/activity/ComponentActivity;"
        && field.name == "mContextAwareHelper"
        && field.type_descriptor == "Landroidx/activity/contextaware/ContextAwareHelper;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/activity/ComponentActivity;"
        && field.name == "mOnBackPressedDispatcher"
        && field.type_descriptor == "Landroidx/activity/OnBackPressedDispatcher;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/activity/ComponentActivity;"
        && field.name == "mContentLayoutId"
        && field.type_descriptor == "I"
    {
        return Some(DexValue::Int(0));
    }

    if field.class_descriptor == "Landroidx/activity/contextaware/ContextAwareHelper;"
        && field.name == "context"
        && field.type_descriptor == "Landroid/content/Context;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Landroidx/fragment/app/FragmentActivity;"
        && field.name == "mFragmentLifecycleRegistry"
        && field.type_descriptor == "Landroidx/lifecycle/LifecycleRegistry;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/fragment/app/FragmentManager;"
        && field.name == "mNonConfig"
        && field.type_descriptor == "Landroidx/fragment/app/FragmentManagerViewModel;"
    {
        // cite: androidx FragmentManager.java#attachController
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/fragment/app/FragmentActivity;"
        && field.name == "mFragments"
        && field.type_descriptor == "Landroidx/fragment/app/FragmentController;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/appcompat/app/AppCompatActivity;"
        && field.name == "mDelegate"
        && field.type_descriptor == "Landroidx/appcompat/app/AppCompatDelegate;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/appcompat/app/AppCompatActivity;"
        && field.name == "mResources"
        && field.type_descriptor == "Landroid/content/res/Resources;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/viewpager2/widget/ViewPager2;"
        && field.name == "mRecyclerView"
        && field.type_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/viewpager2/widget/ViewPager2;"
        && field.name == "mAccessibilityProvider"
        && field.type_descriptor == "Landroidx/viewpager2/widget/ViewPager2$AccessibilityProvider;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/viewpager2/widget/ViewPager2;"
        && field.name == "mCurrentItemDataSetChangeObserver"
        && field.type_descriptor
            == "Landroidx/recyclerview/widget/RecyclerView$AdapterDataObserver;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/viewpager2/widget/ViewPager2;"
        && field.name == "mExternalPageChangeCallbacks"
        && field.type_descriptor == "Landroidx/viewpager2/widget/CompositeOnPageChangeCallback;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/viewpager2/widget/ViewPager2;"
        && field.name == "mPendingAdapterState"
        && field.type_descriptor == "Landroid/os/Parcelable;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Landroidx/recyclerview/widget/RecyclerView;"
        && field.name == "mAdapter"
        && field.type_descriptor == "Landroidx/recyclerview/widget/RecyclerView$Adapter;"
    {
        return Some(DexValue::Null);
    }

    if field.class_descriptor == "Landroidx/lifecycle/LifecycleRegistry;"
        && field.name == "enforceMainThread"
        && field.type_descriptor == "Z"
    {
        return Some(DexValue::Int(0));
    }

    if field.class_descriptor == "Landroidx/lifecycle/LifecycleRegistry;"
        && field.name == "state"
        && field.type_descriptor == "Landroidx/lifecycle/Lifecycle$State;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            "Landroidx/lifecycle/Lifecycle$State;.INITIALIZED",
        )));
    }

    if field.class_descriptor == "Landroidx/lifecycle/LifecycleRegistry;"
        && field.name == "lifecycleOwner"
        && field.type_descriptor == "Ljava/lang/ref/WeakReference;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/savedstate/SavedStateRegistryController;"
        && field.name == "impl"
        && field.type_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
        && field.name == "attached"
        && field.type_descriptor == "Z"
    {
        return Some(DexValue::Int(0));
    }

    if field.class_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
        && field.name == "isRestored"
        && field.type_descriptor == "Z"
    {
        return Some(DexValue::Int(0));
    }

    if field.class_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
        && field.name == "owner"
        && field.type_descriptor == "Landroidx/savedstate/SavedStateRegistryOwner;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    legacy_r8_fields::bootstrap_instance_field(field)
}

pub(in crate::dex_run) fn bootstrap_instance_library_class(
    field: &DexFieldId,
) -> Option<&'static str> {
    match (
        field.class_descriptor.as_str(),
        field.name.as_str(),
        field.type_descriptor.as_str(),
    ) {
        // cite: androidx ContextAwareHelper.kt#listeners
        ("Landroidx/activity/contextaware/ContextAwareHelper;", "listeners", "Ljava/util/Set;") => {
            Some("Ljava/util/concurrent/CopyOnWriteArraySet;")
        }
        // cite: androidx CompositeOnPageChangeCallback.java#mCallbacks
        (
            "Landroidx/viewpager2/widget/CompositeOnPageChangeCallback;",
            "mCallbacks",
            "Ljava/util/List;",
        ) => Some("Ljava/util/ArrayList;"),
        (
            "Lcom/google/android/material/tabs/TabLayout;",
            "selectedListeners",
            "Ljava/util/ArrayList;",
        ) => Some("Ljava/util/ArrayList;"),
        _ => legacy_r8_fields::bootstrap_instance_library_class(field),
    }
}

pub(in crate::dex_run) fn bootstrap_static_library_class(
    field: &DexFieldId,
) -> Option<&'static str> {
    legacy_r8_fields::bootstrap_static_library_class(field)
}

pub(in crate::dex_run) fn bootstrap_instance_field_for_object(
    object: &DexValue,
    field: &DexFieldId,
) -> Option<DexValue> {
    legacy_r8_fields::bootstrap_instance_field_for_object(object, field)
}

pub(in crate::dex_run) fn bootstrap_instance_field_write(field: &DexFieldId) -> bool {
    if let Some(spec) = FrameworkRegistry::global().instance_field(
        field.class_descriptor.as_str(),
        field.name.as_str(),
        field.type_descriptor.as_str(),
    ) {
        return spec.writable;
    }
    if field.class_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
        && field.name == "attached"
        && field.type_descriptor == "Z"
    {
        return true;
    }

    if field.class_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
        && field.name == "isRestored"
        && field.type_descriptor == "Z"
    {
        return true;
    }

    if field.class_descriptor == "Landroidx/savedstate/internal/SavedStateRegistryImpl;"
        && field.name == "restoredState"
        && field.type_descriptor == "Landroid/os/Bundle;"
    {
        return true;
    }

    if field.class_descriptor == "Landroidx/activity/contextaware/ContextAwareHelper;"
        && field.name == "context"
        && field.type_descriptor == "Landroid/content/Context;"
    {
        return true;
    }

    if field.class_descriptor == "Landroidx/lifecycle/LifecycleRegistry;"
        && field.name == "state"
        && field.type_descriptor == "Landroidx/lifecycle/Lifecycle$State;"
    {
        return true;
    }

    false
}

pub(in crate::dex_run) fn default_field_value(field: &DexFieldId) -> Option<DexValue> {
    if field.type_descriptor.starts_with('L') || field.type_descriptor.starts_with('[') {
        return Some(DexValue::Null);
    }

    default_primitive_field_value(field)
}

pub(in crate::dex_run) fn default_array_value(class_descriptor: &str) -> DexValue {
    match class_descriptor
        .strip_prefix('[')
        .and_then(|descriptor| descriptor.chars().next())
    {
        Some('Z' | 'B' | 'C' | 'S' | 'I') => DexValue::Int(0),
        Some('J' | 'D') => DexValue::Long(0),
        Some('F') => DexValue::Int(0),
        Some('L' | '[') => DexValue::Null,
        _ => DexValue::Uninitialized,
    }
}

pub(in crate::dex_run) fn bootstrap_enum_static_field(
    field: &DexFieldId,
    class_descriptor: &str,
    names: &[&str],
) -> Option<DexValue> {
    if field.class_descriptor != class_descriptor || field.type_descriptor != class_descriptor {
        return None;
    }

    if !names.contains(&field.name.as_str()) {
        return None;
    }

    Some(
        crate::framework::java::lang::class::enum_constant_reference(class_descriptor, &field.name),
    )
}

pub(in crate::dex_run) fn bootstrap_enum_names(
    class_descriptor: &str,
) -> Option<&'static [&'static str]> {
    FrameworkRegistry::global().enum_constants(class_descriptor)
}

pub(in crate::dex_run) fn bootstrap_enum_reference_ordinal(value: &DexValue) -> Option<i32> {
    let DexValue::Reference(reference) = value else {
        return None;
    };

    let separator = reference.find(";.")?;
    let class_descriptor = reference.get(..=separator)?;
    let name_start = separator + 2;
    let name_end = reference[name_start..]
        .find(':')
        .map(|offset| name_start + offset)
        .unwrap_or(reference.len());
    let name = reference.get(name_start..name_end)?;

    let ordinal = bootstrap_enum_names(class_descriptor)?
        .iter()
        .position(|candidate| *candidate == name)?;

    i32::try_from(ordinal).ok()
}

pub(in crate::dex_run) fn bootstrap_static_field(field: &DexFieldId) -> Option<DexValue> {
    if let Some(value) = FrameworkRegistry::global().static_field(
        field.class_descriptor.as_str(),
        field.name.as_str(),
        field.type_descriptor.as_str(),
    ) {
        return match value {
            StaticFieldValue::Int(v) => Some(DexValue::Int(v)),
            StaticFieldValue::Long(v) => Some(DexValue::Long(v)),
            StaticFieldValue::Float(v) => Some(DexValue::Float(v)),
            StaticFieldValue::Double(v) => Some(DexValue::Long(v.to_bits() as i64)),
            StaticFieldValue::Str(s) => Some(DexValue::String(std::rc::Rc::from(s))),
            StaticFieldValue::StrArray(_) => None,
            StaticFieldValue::Null => Some(DexValue::Null),
            StaticFieldValue::Dynamic(getter) => {
                let context = FrameworkFieldContext::new(DisplaySize::default());
                getter(&context)
            }
        };
    }

    if let Some(names) = bootstrap_enum_names(&field.class_descriptor) {
        if let Some(value) = bootstrap_enum_static_field(field, &field.class_descriptor, names) {
            return Some(value);
        }
    }

    if field.class_descriptor == "Landroidx/lifecycle/ReportFragment;"
        && field.name == "Companion"
        && field.type_descriptor == "Landroidx/lifecycle/ReportFragment$Companion;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    if field.class_descriptor == "Landroidx/lifecycle/ReportFragment$LifecycleCallbacks;"
        && field.name == "Companion"
        && field.type_descriptor
            == "Landroidx/lifecycle/ReportFragment$LifecycleCallbacks$Companion;"
    {
        return Some(DexValue::Reference(std::rc::Rc::from(
            field.display_signature(),
        )));
    }

    legacy_r8_fields::bootstrap_static_field(field)
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base ResourcesManager.java#getDisplayMetrics
    // cite: frameworks-base DisplayInfo.java#getAppMetrics, getMetricsWithSize
    // cite: frameworks-base DisplayMetrics.java#setToDefaults
    #[test]
    fn system_display_metrics_fields_use_configured_non_default_dimensions() {
        let program =
            DexProgram::with_config(Vec::new(), FenestraConfig::with_display_size(600, 1000));
        let system_metrics =
            DexValue::Reference(std::rc::Rc::from("Landroid/util/DisplayMetrics;.bootstrap"));

        for (name, expected) in [
            ("densityDpi", BOOTSTRAP_DISPLAY_DENSITY_DPI),
            ("noncompatDensityDpi", BOOTSTRAP_DISPLAY_DENSITY_DPI),
            ("widthPixels", 600),
            ("noncompatWidthPixels", 600),
            ("heightPixels", 1000),
            ("noncompatHeightPixels", 1000),
        ] {
            let field = DexFieldId {
                class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
                type_descriptor: "I".to_owned(),
                name: name.to_owned(),
            };

            assert_eq!(
                program.read_bootstrap_instance_field(&system_metrics, &field),
                Some(DexValue::Int(expected))
            );
        }

        for name in [
            "density",
            "scaledDensity",
            "noncompatDensity",
            "noncompatScaledDensity",
        ] {
            let field = DexFieldId {
                class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
                type_descriptor: "F".to_owned(),
                name: name.to_owned(),
            };

            assert_eq!(
                program.read_bootstrap_instance_field(&system_metrics, &field),
                Some(DexValue::Float(BOOTSTRAP_DISPLAY_DENSITY))
            );
        }
    }

    // cite: frameworks-base DisplayMetrics.java#DisplayMetrics
    #[test]
    fn arbitrary_display_metrics_instances_keep_java_zero_defaults() {
        let program =
            DexProgram::with_config(Vec::new(), FenestraConfig::with_display_size(600, 1000));
        let metrics = DexValue::Object(DexObjectRef {
            id: 1,
            class_descriptor: std::rc::Rc::from("Landroid/util/DisplayMetrics;"),
        });

        for name in [
            "densityDpi",
            "noncompatDensityDpi",
            "widthPixels",
            "noncompatWidthPixels",
            "heightPixels",
            "noncompatHeightPixels",
        ] {
            let field = DexFieldId {
                class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
                type_descriptor: "I".to_owned(),
                name: name.to_owned(),
            };

            assert_eq!(
                program.read_bootstrap_instance_field(&metrics, &field),
                Some(DexValue::Int(0))
            );
        }

        for name in [
            "density",
            "scaledDensity",
            "xdpi",
            "ydpi",
            "noncompatDensity",
            "noncompatScaledDensity",
            "noncompatXdpi",
            "noncompatYdpi",
        ] {
            let field = DexFieldId {
                class_descriptor: "Landroid/util/DisplayMetrics;".to_owned(),
                type_descriptor: "F".to_owned(),
                name: name.to_owned(),
            };

            assert_eq!(
                program.read_bootstrap_instance_field(&metrics, &field),
                Some(DexValue::Float(0.0))
            );
        }
    }
}
