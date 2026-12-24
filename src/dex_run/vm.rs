use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use crate::dex::{DexCodeItem, DexFieldId, DexMethodId};
use crate::dex_interpreter::DexValue;
pub(in crate::dex_run) use crate::framework::vm::{LoadedClass, ResolvedMethod};
use crate::resource_table::{ResourceFile, ResourceValue};

// cite: art class_linker.cc#LinkFields
// cite: art art_field.h#GetOffset
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ResolvedInstanceField {
    pub(super) field: Rc<DexFieldId>,
    pub(super) signature: Rc<str>,
    pub(super) declaring_class: String,
    pub(super) type_descriptor: String,
    pub(super) access_flags: u32,
    pub(super) is_volatile: bool,
    pub(super) slot: u16,
    pub(super) default_value: Option<DexValue>,
}

// cite: art class_linker.cc#LinkStaticFields
// cite: art art_field.h#GetOffset
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ResolvedStaticField {
    pub(super) field: Rc<DexFieldId>,
    pub(super) signature: Rc<str>,
    pub(super) declaring_class: String,
    pub(super) type_descriptor: String,
    pub(super) access_flags: u32,
    pub(super) is_volatile: bool,
    pub(super) slot: u16,
    pub(super) default_value: Option<DexValue>,
}

pub(super) const JIT_STATE_WARMING: u8 = 0;
pub(super) const JIT_STATE_UNSUPPORTED: u8 = 1;
pub(super) const JIT_STATE_COMPILED_INT: u8 = 2;
pub(super) const JIT_STATE_COMPILED_OBJ: u8 = 3;
pub(super) const JIT_STATE_COMPILING: u8 = 4;

// cite: art art_method.h#ArtMethod
pub(super) struct CachedCodeItem {
    pub(super) code: DexCodeItem,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(super) jit_state: std::cell::Cell<u8>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(super) jit_count: std::cell::Cell<u32>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(super) jit_int: std::cell::Cell<Option<crate::jit::CompiledIntegerFn>>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(super) jit_obj:
        std::cell::RefCell<Option<(crate::jit::CompiledObjectFn, Rc<crate::jit::CompiledMeta>)>>,
}

impl CachedCodeItem {
    pub(super) fn new(code: DexCodeItem) -> Self {
        Self {
            code,
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_state: std::cell::Cell::new(JIT_STATE_WARMING),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_count: std::cell::Cell::new(0),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_int: std::cell::Cell::new(None),
            #[cfg(all(feature = "jit", not(target_family = "wasm")))]
            jit_obj: std::cell::RefCell::new(None),
        }
    }
}

impl std::ops::Deref for CachedCodeItem {
    type Target = DexCodeItem;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.code
    }
}

impl std::fmt::Debug for CachedCodeItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.code.fmt(f)
    }
}

#[derive(Debug, Default)]
pub(super) struct DexRuntimeCaches {
    pub(super) class_defs: crate::fxhash::FxHashMap<String, Option<Rc<LoadedClass>>>,
    pub(super) code_items: crate::fxhash::FxHashMap<CodeItemKey, Rc<CachedCodeItem>>,
    pub(super) field_ids: Vec<Vec<Option<Rc<DexFieldId>>>>,
    pub(super) method_ids: Vec<Vec<Option<Rc<DexMethodId>>>>,
    pub(super) field_signatures: HashMap<DexFieldId, Rc<str>>,
    pub(super) field_signatures_by_index: Vec<Vec<Option<Rc<str>>>>,
    pub(super) method_proto_descriptors: Vec<Vec<Option<Rc<str>>>>,
    pub(super) field_inline_caches: Vec<Vec<Option<(u32, u16)>>>,
    pub(super) resolved_instance_fields: Vec<Vec<Option<Rc<ResolvedInstanceField>>>>,
    pub(super) resolved_static_fields: Vec<Vec<Option<Rc<ResolvedStaticField>>>>,
    pub(super) strings: Vec<Vec<Option<Rc<str>>>>,
    pub(super) type_descriptors: Vec<Vec<Option<Rc<str>>>>,
    pub(super) class_references: Vec<Vec<Option<Rc<str>>>>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(super) type_layouts: Vec<Vec<Option<u32>>>,
    #[cfg(all(feature = "jit", not(target_family = "wasm")))]
    pub(super) profile: crate::dex3oat::profile::Profile,
    pub(super) resource_values: BTreeMap<u32, Option<ResourceValue>>,
    pub(super) resource_files: BTreeMap<u32, Option<ResourceFile>>,
    pub(super) exact_methods: BTreeMap<MethodLookupKey, Option<Rc<ResolvedMethod>>>,
    pub(super) named_methods: BTreeMap<NamedMethodLookupKey, Vec<ResolvedMethod>>,
    pub(super) class_hierarchy_methods:
        BTreeMap<HierarchyMethodLookupKey, Option<Rc<ResolvedMethod>>>,
    pub(super) interface_hierarchy_methods:
        BTreeMap<HierarchyMethodLookupKey, Option<Rc<ResolvedMethod>>>,
    pub(super) superclass_descriptors: crate::fxhash::FxHashMap<String, Option<String>>,
    pub(super) interface_descriptors: crate::fxhash::FxHashMap<String, Vec<String>>,
    pub(super) builtin_family_hints: BTreeMap<usize, u8>,
    pub(super) direct_code_methods: crate::fxhash::FxHashSet<u64>,
    pub(super) virtual_code_methods:
        crate::fxhash::FxHashMap<u64, crate::fxhash::FxHashSet<String>>,
    pub(super) direct_resolved_methods:
        crate::fxhash::FxHashMap<u64, std::rc::Rc<super::ResolvedMethod>>,
    pub(super) super_resolved_methods:
        crate::fxhash::FxHashMap<u64, std::rc::Rc<super::ResolvedMethod>>,
    pub(super) virtual_resolved_methods: crate::fxhash::FxHashMap<
        u64,
        crate::fxhash::FxHashMap<String, std::rc::Rc<super::ResolvedMethod>>,
    >,
    pub(super) null_assert_args: crate::fxhash::FxHashMap<u64, Option<usize>>,
    pub(super) fast_builtins: Vec<Vec<Option<super::fast_builtins::CachedFastBuiltin>>>,
    pub(super) layout_equals_methods: Vec<Option<super::fast_builtins::LayoutEqualsTarget>>,
    pub(super) layout_hash_code_methods: Vec<Option<super::fast_builtins::LayoutHashCodeTarget>>,
    pub(super) layout_class_refs: Vec<Option<Rc<str>>>,
    pub(super) layout_is_plain_reference: Vec<Option<bool>>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct CodeItemKey {
    pub(super) dex_file_index: usize,
    pub(super) code_offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct MethodLookupKey {
    pub(super) class_descriptor: String,
    pub(super) name: String,
    pub(super) proto_descriptor: String,
}

impl MethodLookupKey {
    pub(super) fn from_method(method: &DexMethodId) -> Self {
        Self {
            class_descriptor: method.class_descriptor.clone(),
            name: method.name.clone(),
            proto_descriptor: method.proto.descriptor(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct NamedMethodLookupKey {
    pub(super) class_descriptor: String,
    pub(super) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct HierarchyMethodLookupKey {
    pub(super) receiver_class_descriptor: String,
    pub(super) method: MethodLookupKey,
}

impl HierarchyMethodLookupKey {
    pub(super) fn from_method(receiver_class_descriptor: &str, method: &DexMethodId) -> Self {
        Self {
            receiver_class_descriptor: receiver_class_descriptor.to_owned(),
            method: MethodLookupKey::from_method(method),
        }
    }
}
