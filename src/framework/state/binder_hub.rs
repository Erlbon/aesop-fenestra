use crate::framework::reachability::Holds;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::dex_interpreter::DexValue;
use crate::framework::vm::FrameworkVm;

struct Endpoint {
    vm: Weak<dyn FrameworkVm>,
    binder: DexValue,
}

// cite: frameworks-native ProcessState.cpp#getStrongProxyForHandle, lookupHandleLocked
#[derive(Default)]
pub(crate) struct BinderHub {
    endpoints: RefCell<Vec<Endpoint>>,
}

impl BinderHub {
    pub(crate) fn register(&self, vm: &Rc<dyn FrameworkVm>, binder: DexValue) -> i32 {
        let mut endpoints = self.endpoints.borrow_mut();
        endpoints.push(Endpoint {
            vm: Rc::downgrade(vm),
            binder,
        });
        endpoints.len() as i32
    }

    // cite: frameworks-native ProcessState.cpp#lookupHandleLocked
    pub(crate) fn handle_for(&self, vm: &Rc<dyn FrameworkVm>, binder: &DexValue) -> i32 {
        let known = self.endpoints.borrow().iter().position(|endpoint| {
            endpoint.vm.as_ptr().cast::<()>() == Rc::as_ptr(vm).cast::<()>()
                && endpoint.binder == *binder
        });
        match known {
            Some(index) => index as i32 + 1,
            None => self.register(vm, binder.clone()),
        }
    }

    pub(crate) fn endpoint(&self, handle: i32) -> Option<(Rc<dyn FrameworkVm>, DexValue)> {
        let endpoints = self.endpoints.borrow();
        let endpoint = endpoints.get(usize::try_from(handle.checked_sub(1)?).ok()?)?;
        Some((endpoint.vm.upgrade()?, endpoint.binder.clone()))
    }
}

impl Holds for BinderHub {
    // cite: frameworks-base android_util_Binder.cpp#JavaBBinder, mObject
    fn held(&self, numbers: &mut Vec<u64>) {
        for Endpoint { vm: _, binder } in self.endpoints.borrow().iter() {
            binder.held(numbers);
        }
    }
}
