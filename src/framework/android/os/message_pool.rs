use crate::dex_interpreter::DexValue;
use crate::framework::helpers::value_class_descriptor;
use crate::framework::vm::FrameworkVm;

const MESSAGE: &str = "Landroid/os/Message;";
// cite: frameworks-base Message.java#MAX_POOL_SIZE
const MAX_POOL_SIZE: usize = 50;

// cite: frameworks-base Message.java#obtain
pub(crate) fn obtain(vm: &dyn FrameworkVm) -> DexValue {
    let pooled = vm.framework().message_pool.borrow_mut().pop();
    pooled.unwrap_or_else(|| vm.allocate_object(MESSAGE.to_owned()))
}

// cite: frameworks-base Message.java#recycleUnchecked
pub(crate) fn recycle_if_message(vm: &dyn FrameworkVm, runnable: &DexValue) {
    if value_class_descriptor(runnable) != Some(MESSAGE) {
        return;
    }
    vm.reset_stored_instance_fields(runnable);
    let mut pool = vm.framework().message_pool.borrow_mut();
    if pool.len() < MAX_POOL_SIZE {
        pool.push(runnable.clone());
    }
}
