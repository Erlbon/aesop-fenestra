use std::cell::RefCell;
use std::ffi::{c_char, CStr};
use std::sync::OnceLock;

use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualProtect, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_READWRITE,
};

use crate::dex_interpreter::DexValue;

const FUNCTIONS: usize = 233;
const RESERVED: usize = 4;
const FIND_CLASS: usize = 6;
const THROW_NEW: usize = 14;
const THUNK_SIZE: usize = 17;

enum Local {
    Class(String),
    Value(DexValue),
}

#[derive(Default)]
struct Locals {
    references: Vec<Local>,
    thrown: Option<(String, String)>,
}

thread_local! {
    static LOCALS: RefCell<Locals> = RefCell::default();
}

fn add_local(local: Local) -> u64 {
    LOCALS.with_borrow_mut(|locals| {
        locals.references.push(local);
        locals.references.len() as u64
    })
}

pub(super) fn clear() {
    LOCALS.set(Locals::default());
}

pub(super) fn reference(value: DexValue) -> u64 {
    add_local(Local::Value(value))
}

pub(super) fn class_reference(descriptor: &str) -> u64 {
    add_local(Local::Class(descriptor.to_owned()))
}

pub(super) fn value_of(reference: u64) -> Option<DexValue> {
    LOCALS.with_borrow(|locals| {
        let index = usize::try_from(reference).ok()?.checked_sub(1)?;
        match locals.references.get(index)? {
            Local::Value(value) => Some(value.clone()),
            Local::Class(_) => None,
        }
    })
}

pub(super) fn take_thrown() -> Option<(String, String)> {
    LOCALS.with_borrow_mut(|locals| locals.thrown.take())
}

unsafe fn text(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

// cite: art jni_internal.cc#FindClass
unsafe extern "sysv64" fn find_class(_environment: u64, name: *const c_char) -> u64 {
    let descriptor = format!("L{};", unsafe { text(name) });
    add_local(Local::Class(descriptor))
}

// cite: art jni_internal.cc#ThrowNew
unsafe extern "sysv64" fn throw_new(_environment: u64, class: u64, message: *const c_char) -> i32 {
    let message = unsafe { text(message) };
    LOCALS.with_borrow_mut(|locals| {
        let index = (class as usize).wrapping_sub(1);
        let Some(Local::Class(descriptor)) = locals.references.get(index) else {
            return -1;
        };
        locals.thrown = Some((descriptor.clone(), message));
        0
    })
}

unsafe extern "sysv64" fn missing_function(index: u32) -> ! {
    eprintln!("FIXME missing primitive: JNI function {index}; the native library cannot continue");
    std::process::abort();
}

// cite: art jni_internal.cc#gJniNativeInterface
fn build_table() -> Result<usize, String> {
    let size = FUNCTIONS * THUNK_SIZE;
    let thunks = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            size,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if thunks.is_null() {
        return Err("out of memory".to_owned());
    }
    let mut table = vec![0usize; FUNCTIONS];
    for (index, slot) in table.iter_mut().enumerate().skip(RESERVED) {
        let mut code = vec![0xbf];
        code.extend((index as u32).to_le_bytes());
        code.extend([0x48, 0xb8]);
        code.extend((missing_function as *const () as u64).to_le_bytes());
        code.extend([0xff, 0xe0]);
        let at = unsafe { thunks.cast::<u8>().add(index * THUNK_SIZE) };
        unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), at, code.len()) };
        *slot = at as usize;
    }
    let mut previous = 0;
    if unsafe { VirtualProtect(thunks, size, PAGE_EXECUTE_READ, &mut previous) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    table[FIND_CLASS] = find_class as *const () as usize;
    table[THROW_NEW] = throw_new as *const () as usize;
    Ok(table.leak().as_ptr() as usize)
}

pub(super) fn environment() -> Result<u64, String> {
    static ENVIRONMENT: OnceLock<Result<usize, String>> = OnceLock::new();
    ENVIRONMENT
        .get_or_init(|| {
            build_table().map(|table| std::ptr::from_ref(Box::leak(Box::new(table))) as usize)
        })
        .clone()
        .map(|address| address as u64)
}
