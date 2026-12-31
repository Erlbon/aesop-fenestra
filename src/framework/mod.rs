pub(crate) mod android;
pub(crate) mod androidx;
pub(crate) mod bootstrap;
pub(crate) mod call;
pub(crate) mod constants;
pub(crate) mod dalvik;
pub(crate) mod helpers;
pub(crate) mod java;
pub(crate) mod java_calls;
pub(crate) mod javax;
pub(crate) mod jdk;
pub(crate) mod libcore_math;
pub(crate) mod model;
pub(crate) mod org;
pub(crate) mod pre_dispatch;
pub(crate) mod prelude;
pub(crate) mod reachability;
pub(crate) mod state;
pub(crate) mod sun;
pub(crate) mod vm;

use std::sync::OnceLock;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::fxhash::FxHashMap;

pub(crate) use call::{FrameworkCall, FrameworkFieldContext};
pub(crate) use pre_dispatch::method_has_host_observer;

pub(crate) const ACC_PUBLIC: u32 = 0x0001;
pub(crate) const ACC_STATIC: u32 = 0x0008;
pub(crate) const ACC_FINAL: u32 = 0x0010;
pub(crate) const ACC_INTERFACE: u32 = 0x0200;
pub(crate) const ACC_ABSTRACT: u32 = 0x0400;
// cite: art modifiers.h#kAccEnum
pub(crate) const ACC_ENUM: u32 = 0x4000;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameworkNewInstanceKind {
    Abstract,
    MissingZeroArgumentConstructor,
    PublicZeroArgumentConstructor,
}

pub(crate) type FrameworkMethodFn =
    fn(&mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>>;

pub(crate) type StaticFieldGetterFn = fn(&FrameworkFieldContext<'_>) -> Option<DexValue>;

pub(crate) type InstanceFieldGetterFn =
    fn(&FrameworkFieldContext<'_>, &DexValue) -> Option<DexValue>;

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(crate) enum StaticFieldValue {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Str(&'static str),
    StrArray(&'static [&'static str]),
    Null,
    Dynamic(StaticFieldGetterFn),
}

#[derive(Clone, Copy)]
pub(crate) struct StaticFieldSpec {
    pub(crate) name: &'static str,
    pub(crate) type_descriptor: &'static str,
    pub(crate) value: StaticFieldValue,
}

impl StaticFieldSpec {
    pub(crate) const fn int(name: &'static str, value: i32) -> Self {
        Self {
            name,
            type_descriptor: "I",
            value: StaticFieldValue::Int(value),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct InstanceFieldSpec {
    pub(crate) name: &'static str,
    pub(crate) type_descriptor: &'static str,
    pub(crate) default: InstanceFieldGetterFn,
    pub(crate) writable: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct MethodSpec {
    pub(crate) name: &'static str,
    pub(crate) proto: &'static str,
    pub(crate) handler: FrameworkMethodFn,
}

macro_rules! methods {
    ($($name:literal $proto:expr => $handler:expr),* $(,)?) => {
        &[$($crate::framework::MethodSpec { name: $name, proto: $proto, handler: $handler }),*]
    };
}
pub(crate) use methods;

pub(crate) type HandlerResult = Result<Option<DexExecutionResult>>;

#[derive(Clone, Copy)]
pub(crate) struct FrameworkClassSpec {
    pub(crate) descriptor: &'static str,
    pub(crate) superclass: Option<&'static str>,
    pub(crate) interfaces: &'static [&'static str],
    pub(crate) modifiers: u32,
    pub(crate) new_instance: Option<FrameworkNewInstanceKind>,
    pub(crate) enum_constants: &'static [&'static str],
    pub(crate) static_fields: &'static [StaticFieldSpec],
    pub(crate) instance_fields: &'static [InstanceFieldSpec],
    pub(crate) methods: &'static [MethodSpec],
}

pub(crate) struct FrameworkRegistry {
    classes: FxHashMap<&'static str, &'static FrameworkClassSpec>,
    methods: FxHashMap<(&'static str, &'static str, &'static str), FrameworkMethodFn>,
    static_fields: FxHashMap<(&'static str, &'static str, &'static str), StaticFieldValue>,
    instance_fields: FxHashMap<(&'static str, &'static str, &'static str), InstanceFieldSpec>,
}

impl FrameworkRegistry {
    pub(crate) fn global() -> &'static Self {
        static REGISTRY: OnceLock<FrameworkRegistry> = OnceLock::new();
        REGISTRY.get_or_init(|| {
            let mut registry = Self::build_from_packages(&[
                android::ALL_CLASS_GROUPS,
                androidx::ALL_CLASS_GROUPS,
                dalvik::ALL_CLASS_GROUPS,
                java::ALL_CLASS_GROUPS,
                javax::ALL_CLASS_GROUPS,
                jdk::ALL_CLASS_GROUPS,
                libcore_math::ALL_CLASS_GROUPS,
                org::ALL_CLASS_GROUPS,
                sun::ALL_CLASS_GROUPS,
            ]);
            registry.add_library_natives(java::io::file_system::NATIVES);
            registry.add_library_natives(java::io::io_bridge::NATIVES);
            registry.add_library_natives(java::io::serialization::NATIVES);
            registry.add_library_natives(java::lang::primitives::NATIVES);
            registry.add_library_natives(java::lang::process::NATIVES);
            registry.add_library_natives(java::lang::reflect::NATIVES);
            registry.add_library_natives(java::lang::system_math::NATIVES);
            for (class, field) in java::lang::primitives::BOX_VALUES {
                let key = (*class, field.name, field.type_descriptor);
                registry.instance_fields.insert(key, *field);
            }
            registry.add_library_natives(java::net::channels::NATIVES);
            registry.add_library_natives(java::util::zip::NATIVES);
            registry.add_library_natives(org::expat::NATIVES);
            registry.add_library_natives(&[android::icu::library_natives::NATIVES]);
            registry.add_library_natives(&[java::text::collators::NATIVES]);
            registry
        })
    }

    fn add_library_natives(&mut self, natives: &[(&'static str, &'static [MethodSpec])]) {
        for (class_descriptor, methods) in natives {
            for method in *methods {
                self.methods.insert(
                    (class_descriptor, method.name, method.proto),
                    method.handler,
                );
            }
        }
    }

    pub(crate) fn build_from_packages(packages: &[&[&'static [FrameworkClassSpec]]]) -> Self {
        let mut groups = Vec::new();
        for pkg in packages {
            groups.extend_from_slice(pkg);
        }
        Self::build(&groups)
    }

    pub(crate) fn build(groups: &[&'static [FrameworkClassSpec]]) -> Self {
        let mut classes = FxHashMap::default();
        let mut methods = FxHashMap::default();
        let mut static_fields = FxHashMap::default();
        let mut instance_fields = FxHashMap::default();

        for group in groups {
            for spec in *group {
                assert!(
                    classes.insert(spec.descriptor, spec).is_none(),
                    "duplicate FrameworkClassSpec registration for {}",
                    spec.descriptor
                );
                for field in spec.static_fields {
                    assert!(
                        static_fields
                            .insert(
                                (spec.descriptor, field.name, field.type_descriptor),
                                field.value
                            )
                            .is_none(),
                        "duplicate StaticFieldSpec registration for {}.{}",
                        spec.descriptor,
                        field.name
                    );
                }
                for field in spec.instance_fields {
                    assert!(
                        instance_fields
                            .insert((spec.descriptor, field.name, field.type_descriptor), *field)
                            .is_none(),
                        "duplicate InstanceFieldSpec registration for {}.{}",
                        spec.descriptor,
                        field.name
                    );
                }
                for method in spec.methods {
                    assert!(
                        methods
                            .insert((spec.descriptor, method.name, method.proto), method.handler)
                            .is_none(),
                        "duplicate MethodSpec registration for {}.{}{}",
                        spec.descriptor,
                        method.name,
                        method.proto
                    );
                }
            }
        }

        Self {
            classes,
            methods,
            static_fields,
            instance_fields,
        }
    }

    #[inline]
    pub(crate) fn class(&self, descriptor: &str) -> Option<&'static FrameworkClassSpec> {
        self.classes.get(descriptor).copied()
    }

    #[inline]
    pub(crate) fn is_framework_class(&self, descriptor: &str) -> bool {
        self.classes.contains_key(descriptor)
    }

    #[inline]
    pub(crate) fn direct_interfaces(&self, descriptor: &str) -> Option<&'static [&'static str]> {
        Some(self.class(descriptor)?.interfaces)
    }

    #[inline]
    pub(crate) fn is_interface(&self, descriptor: &str) -> bool {
        self.class(descriptor)
            .is_some_and(|spec| spec.modifiers & ACC_INTERFACE != 0)
    }

    #[inline]
    pub(crate) fn modifiers(&self, descriptor: &str) -> Option<u32> {
        Some(self.class(descriptor)?.modifiers)
    }

    #[inline]
    pub(crate) fn new_instance_kind(&self, descriptor: &str) -> Option<FrameworkNewInstanceKind> {
        let spec = self.class(descriptor)?;
        if spec.modifiers & (ACC_INTERFACE | ACC_ABSTRACT) != 0 {
            return Some(FrameworkNewInstanceKind::Abstract);
        }
        spec.new_instance
    }

    #[inline]
    pub(crate) fn enum_constants(&self, descriptor: &str) -> Option<&'static [&'static str]> {
        let constants = self.class(descriptor)?.enum_constants;
        (!constants.is_empty()).then_some(constants)
    }

    #[inline]
    pub(crate) fn method(
        &self,
        class_descriptor: &str,
        name: &str,
        proto: &str,
    ) -> Option<FrameworkMethodFn> {
        self.methods.get(&(class_descriptor, name, proto)).copied()
    }

    // cite: art class.cc#FindInterfaceMethod
    pub(crate) fn interface_method(
        &self,
        interface: &str,
        name: &str,
        proto: &str,
    ) -> Option<FrameworkMethodFn> {
        let spec = self.class(interface)?;
        if spec.modifiers & ACC_INTERFACE == 0 {
            return None;
        }
        spec.interfaces.iter().find_map(|parent| {
            self.method(parent, name, proto)
                .or_else(|| self.interface_method(parent, name, proto))
        })
    }

    pub(crate) fn resolve_method_owner(
        &self,
        class_descriptor: &str,
        name: &str,
        proto: &str,
    ) -> Option<(&'static str, FrameworkMethodFn)> {
        let mut current = Some(class_descriptor);
        let mut depth = 0;
        while let Some(desc) = current {
            if depth > 64 {
                break;
            }
            depth += 1;
            if let Some(spec) = self.classes.get(desc).copied() {
                if let Some(handler) = self.methods.get(&(spec.descriptor, name, proto)).copied() {
                    return Some((spec.descriptor, handler));
                }
                current = spec.superclass;
            } else {
                break;
            }
        }
        None
    }

    #[inline]
    pub(crate) fn static_field(
        &self,
        class_descriptor: &str,
        name: &str,
        type_descriptor: &str,
    ) -> Option<StaticFieldValue> {
        self.static_fields
            .get(&(class_descriptor, name, type_descriptor))
            .copied()
    }

    pub(crate) fn static_field_type(
        &self,
        class_descriptor: &str,
        name: &str,
    ) -> Option<&'static str> {
        self.static_fields
            .keys()
            .find(|(class, field, _)| *class == class_descriptor && *field == name)
            .map(|(_, _, type_descriptor)| *type_descriptor)
    }

    pub(crate) fn static_field_names(&self, class_descriptor: &str) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = self
            .static_fields
            .keys()
            .filter(|(class, _, _)| *class == class_descriptor)
            .map(|(_, field, _)| *field)
            .collect();
        names.sort_unstable();
        names
    }

    pub(crate) fn instance_field_type(
        &self,
        class_descriptor: &str,
        name: &str,
    ) -> Option<&'static str> {
        self.classes
            .get(class_descriptor)?
            .instance_fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| field.type_descriptor)
    }

    #[inline]
    pub(crate) fn instance_field(
        &self,
        class_descriptor: &str,
        name: &str,
        type_descriptor: &str,
    ) -> Option<InstanceFieldSpec> {
        self.instance_fields
            .get(&(class_descriptor, name, type_descriptor))
            .copied()
    }

    #[cfg(test)]
    pub(crate) fn all_classes(&self) -> impl Iterator<Item = &'static FrameworkClassSpec> + '_ {
        self.classes.values().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framework_registry_builds_without_duplicates_or_broken_hierarchy() {
        let registry = FrameworkRegistry::global();
        for spec in registry.all_classes() {
            if let Some(superclass) = spec.superclass {
                assert!(
                    registry.is_framework_class(superclass)
                        || crate::java_library::has_class(superclass),
                    "superclass {superclass} of {} is not registered",
                    spec.descriptor
                );
            }
            for interface in spec.interfaces {
                assert!(
                    registry.is_framework_class(interface)
                        || crate::java_library::has_class(interface),
                    "interface {interface} of {} is not registered",
                    spec.descriptor
                );
            }
        }
    }

    fn registry_is_assignable(from: &str, target: &str) -> bool {
        if from == target || target == "Ljava/lang/Object;" {
            return true;
        }
        let registry = FrameworkRegistry::global();
        let mut stack = vec![from];
        let mut visited = std::collections::HashSet::new();
        while let Some(desc) = stack.pop() {
            if !visited.insert(desc) {
                continue;
            }
            if desc == target {
                return true;
            }
            if let Some(spec) = registry.class(desc) {
                if let Some(superclass) = spec.superclass {
                    stack.push(superclass);
                }
                for interface in spec.interfaces {
                    stack.push(interface);
                }
            }
        }
        false
    }

    // cite: frameworks-base SpannableString.java#SpannableString
    // cite: frameworks-base StaticLayout.java#StaticLayout
    // cite: frameworks-base BoringLayout.java#BoringLayout, Metrics
    // cite: frameworks-base TextPaint.java#TextPaint
    // cite: frameworks-base ForegroundColorSpan.java#ForegroundColorSpan
    #[test]
    fn android_text_pilot_classes_expose_complete_aosp_hierarchy() {
        assert!(registry_is_assignable(
            "Landroid/text/SpannableString;",
            "Landroid/text/SpannableStringInternal;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/SpannableString;",
            "Landroid/text/Spannable;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/SpannableString;",
            "Landroid/text/Spanned;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/SpannableString;",
            "Landroid/text/GetChars;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/SpannableString;",
            "Ljava/lang/CharSequence;"
        ));

        assert!(registry_is_assignable(
            "Landroid/text/StaticLayout;",
            "Landroid/text/Layout;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/StaticLayout;",
            "Ljava/lang/Object;"
        ));

        assert!(registry_is_assignable(
            "Landroid/text/BoringLayout;",
            "Landroid/text/Layout;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/BoringLayout;",
            "Landroid/text/TextUtils$EllipsizeCallback;"
        ));

        assert!(registry_is_assignable(
            "Landroid/text/BoringLayout$Metrics;",
            "Landroid/graphics/Paint$FontMetricsInt;"
        ));

        assert!(registry_is_assignable(
            "Landroid/text/TextPaint;",
            "Landroid/graphics/Paint;"
        ));

        assert!(registry_is_assignable(
            "Landroid/text/style/ForegroundColorSpan;",
            "Landroid/text/style/CharacterStyle;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/style/ForegroundColorSpan;",
            "Landroid/text/style/UpdateAppearance;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/style/ForegroundColorSpan;",
            "Landroid/text/ParcelableSpan;"
        ));
        assert!(registry_is_assignable(
            "Landroid/text/style/ForegroundColorSpan;",
            "Landroid/os/Parcelable;"
        ));
    }

    // cite: frameworks-base Matrix.java#Matrix, reset, setTranslate, preTranslate, postTranslate, setValues, getValues
    // cite: frameworks-base Canvas.java#Canvas, translate, rotate, concat, drawRenderNode
    // cite: frameworks-base RenderNode.java#hasDisplayList, discardDisplayList, getUniqueId
    #[test]
    fn fast_builtins_android_graphics_methods_match_framework_registry() {
        let registry = FrameworkRegistry::global();
        let fast_android_methods = [
            ("Landroid/graphics/Canvas;", "<init>", "()V"),
            ("Landroid/graphics/Canvas;", "translate", "(FF)V"),
            ("Landroid/graphics/Canvas;", "rotate", "(F)V"),
            (
                "Landroid/graphics/Canvas;",
                "concat",
                "(Landroid/graphics/Matrix;)V",
            ),
            (
                "Landroid/graphics/Canvas;",
                "drawRenderNode",
                "(Landroid/graphics/RenderNode;)V",
            ),
            ("Landroid/graphics/Matrix;", "<init>", "()V"),
            ("Landroid/graphics/Matrix;", "reset", "()V"),
            ("Landroid/graphics/Matrix;", "setTranslate", "(FF)V"),
            ("Landroid/graphics/Matrix;", "preTranslate", "(FF)Z"),
            ("Landroid/graphics/Matrix;", "postTranslate", "(FF)Z"),
            ("Landroid/graphics/Matrix;", "setValues", "([F)V"),
            ("Landroid/graphics/Matrix;", "getValues", "([F)V"),
            ("Landroid/graphics/RenderNode;", "hasDisplayList", "()Z"),
            ("Landroid/graphics/RenderNode;", "discardDisplayList", "()V"),
            ("Landroid/graphics/RenderNode;", "getUniqueId", "()J"),
        ];
        for (class, name, proto) in fast_android_methods {
            assert!(
                registry.method(class, name, proto).is_some(),
                "fast_builtins Android method {class}->{name}{proto} is missing from FrameworkRegistry"
            );
        }
    }

    // cite: frameworks-base RecordingCanvas.java#RecordingCanvas
    // cite: frameworks-base RippleDrawable.java#RippleDrawable
    // cite: frameworks-base EditText.java#EditText
    // cite: frameworks-base ImageButton.java#ImageButton
    // cite: frameworks-base SQLiteCursor.java#SQLiteCursor
    #[test]
    fn migrated_framework_clusters_expose_complete_aosp_hierarchies() {
        assert!(registry_is_assignable(
            "Landroid/graphics/RecordingCanvas;",
            "Landroid/graphics/BaseRecordingCanvas;"
        ));
        assert!(registry_is_assignable(
            "Landroid/graphics/RecordingCanvas;",
            "Landroid/graphics/Canvas;"
        ));
        assert!(registry_is_assignable(
            "Landroid/graphics/RecordingCanvas;",
            "Landroid/graphics/BaseCanvas;"
        ));

        assert!(registry_is_assignable(
            "Landroid/graphics/drawable/RippleDrawable;",
            "Landroid/graphics/drawable/LayerDrawable;"
        ));
        assert!(registry_is_assignable(
            "Landroid/graphics/drawable/RippleDrawable;",
            "Landroid/graphics/drawable/Drawable;"
        ));
        assert!(registry_is_assignable(
            "Landroid/graphics/drawable/RippleDrawable;",
            "Landroid/graphics/drawable/Drawable$Callback;"
        ));

        assert!(registry_is_assignable(
            "Landroid/widget/EditText;",
            "Landroid/widget/TextView;"
        ));
        assert!(registry_is_assignable(
            "Landroid/widget/EditText;",
            "Landroid/view/View;"
        ));
        assert!(registry_is_assignable(
            "Landroid/widget/EditText;",
            "Landroid/view/ViewTreeObserver$OnPreDrawListener;"
        ));

        assert!(registry_is_assignable(
            "Landroid/widget/ImageButton;",
            "Landroid/widget/ImageView;"
        ));
        assert!(registry_is_assignable(
            "Landroid/widget/ImageButton;",
            "Landroid/view/View;"
        ));

        assert!(registry_is_assignable(
            "Landroid/database/sqlite/SQLiteCursor;",
            "Landroid/database/AbstractWindowedCursor;"
        ));
        assert!(registry_is_assignable(
            "Landroid/database/sqlite/SQLiteCursor;",
            "Landroid/database/AbstractCursor;"
        ));
        assert!(registry_is_assignable(
            "Landroid/database/sqlite/SQLiteCursor;",
            "Landroid/database/CrossProcessCursor;"
        ));
        assert!(registry_is_assignable(
            "Landroid/database/sqlite/SQLiteCursor;",
            "Landroid/database/Cursor;"
        ));
        assert!(registry_is_assignable(
            "Landroid/database/sqlite/SQLiteCursor;",
            "Ljava/io/Closeable;"
        ));
        assert!(FrameworkRegistry::global()
            .resolve_method_owner("Landroid/database/sqlite/SQLiteCursor;", "close", "()V")
            .is_some());
    }
}
