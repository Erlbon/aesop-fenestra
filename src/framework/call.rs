use std::cell::{Ref, RefMut};

use crate::config::DisplaySize;
use crate::dex::{DexFieldId, DexMethodId};
use crate::dex_interpreter::{DexInvocation, DexValue};

use super::helpers::{dex_value_is_object_like, map_identity_key, value_class_descriptor};
use super::state::{
    AnimationState, AppState, AudioState, CollectionState, GlesState, GraphicsState, IoNetState,
    NioBufferState, ParcelState, ResourcesState, StorageState, TextState, ViewState,
};
use super::vm::FrameworkVm;

#[allow(dead_code)]
pub(crate) struct FrameworkFieldContext<'a> {
    display_size: DisplaySize,
    _marker: std::marker::PhantomData<&'a ()>,
}

#[allow(dead_code)]
impl<'a> FrameworkFieldContext<'a> {
    pub(crate) fn new(display_size: DisplaySize) -> Self {
        Self {
            display_size,
            _marker: std::marker::PhantomData,
        }
    }

    pub(crate) fn display_size(&self) -> DisplaySize {
        self.display_size
    }
}

#[allow(dead_code)]
pub(crate) struct FrameworkCall<'a> {
    vm: &'a dyn FrameworkVm,
    method: &'a DexMethodId,
    invocation: Option<&'a DexInvocation>,
    depth: usize,
    caller_class: Option<&'a str>,
}

#[allow(dead_code)]
impl<'a> FrameworkCall<'a> {
    pub(crate) fn new(
        vm: &'a dyn FrameworkVm,
        method: &'a DexMethodId,
        invocation: Option<&'a DexInvocation>,
        depth: usize,
        caller_class: Option<&'a str>,
    ) -> Self {
        Self {
            vm,
            method,
            invocation,
            depth,
            caller_class,
        }
    }

    #[inline]
    pub(crate) fn method(&self) -> &'a DexMethodId {
        self.method
    }

    #[inline]
    pub(crate) fn invocation(&self) -> Option<&'a DexInvocation> {
        self.invocation
    }

    #[inline]
    pub(crate) fn args(&self) -> Option<&'a [DexValue]> {
        Some(self.invocation?.arguments.as_slice())
    }

    #[inline]
    pub(crate) fn arg(&self, index: usize) -> Option<&'a DexValue> {
        self.invocation?.arguments.get(index)
    }

    #[inline]
    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    #[inline]
    pub(crate) fn caller_class(&self) -> Option<&'a str> {
        self.caller_class
    }

    #[inline]
    pub(crate) fn vm(&self) -> &'a (dyn FrameworkVm + 'a) {
        self.vm
    }

    #[inline]
    pub(crate) fn alloc_object(&self, class_descriptor: &str) -> DexValue {
        self.vm.allocate_object(class_descriptor.to_owned())
    }

    #[inline]
    pub(crate) fn alloc_filled_array(
        &self,
        class_descriptor: &str,
        values: Vec<DexValue>,
    ) -> DexValue {
        self.vm
            .allocate_filled_array(class_descriptor.to_owned(), values)
    }

    #[inline]
    pub(crate) fn read_field(&self, object: &DexValue, field: &DexFieldId) -> Option<DexValue> {
        self.vm.read_stored_instance_field(object, field)
    }

    #[inline]
    pub(crate) fn write_field(
        &self,
        object: &DexValue,
        field: &DexFieldId,
        value: DexValue,
    ) -> bool {
        self.vm.write_stored_instance_field(object, field, value)
    }

    #[inline]
    pub(crate) fn remove_field(&self, object: &DexValue, field: &DexFieldId) {
        self.vm.remove_stored_instance_field(object, field);
    }

    #[inline]
    pub(crate) fn char_sequence_text(&self, value: &DexValue) -> Option<String> {
        self.vm.char_sequence_text(value)
    }

    #[inline]
    pub(crate) fn value_is_object_like(&self, value: &DexValue) -> bool {
        dex_value_is_object_like(value)
    }

    #[inline]
    pub(crate) fn value_identity_key(&self, value: &DexValue) -> String {
        map_identity_key(value)
    }

    #[inline]
    pub(crate) fn value_class_descriptor<'b>(&self, value: &'b DexValue) -> Option<&'b str> {
        value_class_descriptor(value)
    }

    #[inline]
    pub(crate) fn text(&self) -> Ref<'a, TextState> {
        self.vm.framework().text.borrow()
    }

    #[inline]
    pub(crate) fn text_mut(&self) -> RefMut<'a, TextState> {
        self.vm.framework().text.borrow_mut()
    }

    #[inline]
    pub(crate) fn animation(&self) -> Ref<'a, AnimationState> {
        self.vm.framework().animation.borrow()
    }

    #[inline]
    pub(crate) fn animation_mut(&self) -> RefMut<'a, AnimationState> {
        self.vm.framework().animation.borrow_mut()
    }

    #[inline]
    pub(crate) fn collections(&self) -> Ref<'a, CollectionState> {
        self.vm.framework().collections.borrow()
    }

    #[inline]
    pub(crate) fn collections_mut(&self) -> RefMut<'a, CollectionState> {
        self.vm.framework().collections.borrow_mut()
    }

    #[inline]
    pub(crate) fn graphics(&self) -> Ref<'a, GraphicsState> {
        self.vm.framework().graphics.borrow()
    }

    #[inline]
    pub(crate) fn graphics_mut(&self) -> RefMut<'a, GraphicsState> {
        self.vm.framework().graphics.borrow_mut()
    }

    #[inline]
    pub(crate) fn view(&self) -> Ref<'a, ViewState> {
        self.vm.framework().view.borrow()
    }

    #[inline]
    pub(crate) fn view_mut(&self) -> RefMut<'a, ViewState> {
        self.vm.framework().view.borrow_mut()
    }

    #[inline]
    pub(crate) fn app(&self) -> Ref<'a, AppState> {
        self.vm.framework().app.borrow()
    }

    #[inline]
    pub(crate) fn app_mut(&self) -> RefMut<'a, AppState> {
        self.vm.framework().app.borrow_mut()
    }

    #[inline]
    pub(crate) fn resources(&self) -> Ref<'a, ResourcesState> {
        self.vm.framework().resources.borrow()
    }

    #[inline]
    pub(crate) fn resources_mut(&self) -> RefMut<'a, ResourcesState> {
        self.vm.framework().resources.borrow_mut()
    }

    #[inline]
    pub(crate) fn storage(&self) -> Ref<'a, StorageState> {
        self.vm.framework().storage.borrow()
    }

    #[inline]
    pub(crate) fn storage_mut(&self) -> RefMut<'a, StorageState> {
        self.vm.framework().storage.borrow_mut()
    }

    #[inline]
    pub(crate) fn io_net(&self) -> Ref<'a, IoNetState> {
        self.vm.framework().io_net.borrow()
    }

    #[inline]
    pub(crate) fn io_net_mut(&self) -> RefMut<'a, IoNetState> {
        self.vm.framework().io_net.borrow_mut()
    }

    #[inline]
    pub(crate) fn nio(&self) -> Ref<'a, NioBufferState> {
        self.vm.framework().nio.borrow()
    }

    #[inline]
    pub(crate) fn nio_mut(&self) -> RefMut<'a, NioBufferState> {
        self.vm.framework().nio.borrow_mut()
    }

    #[inline]
    pub(crate) fn gles(&self) -> Ref<'a, GlesState> {
        self.vm.framework().gles.borrow()
    }

    #[inline]
    pub(crate) fn gles_mut(&self) -> RefMut<'a, GlesState> {
        self.vm.framework().gles.borrow_mut()
    }

    #[inline]
    pub(crate) fn audio(&self) -> Ref<'a, AudioState> {
        self.vm.framework().audio.borrow()
    }

    #[inline]
    pub(crate) fn audio_mut(&self) -> RefMut<'a, AudioState> {
        self.vm.framework().audio.borrow_mut()
    }

    #[inline]
    pub(crate) fn parcel(&self) -> Ref<'a, ParcelState> {
        self.vm.framework().parcel.borrow()
    }

    #[inline]
    pub(crate) fn parcel_mut(&self) -> RefMut<'a, ParcelState> {
        self.vm.framework().parcel.borrow_mut()
    }

    #[inline]
    pub(crate) fn display_size(&self) -> DisplaySize {
        self.vm.display_size()
    }
}
