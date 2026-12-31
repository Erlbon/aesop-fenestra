use std::cell::Cell;
use std::ffi::{c_char, c_void};
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, FILE_MAP_WRITE, PAGE_READONLY, PAGE_READWRITE,
};

use super::files;

const EIO: i32 = 5;
const EBADF: i32 = 9;
const EACCES: i32 = 13;
const EINVAL: i32 = 22;
const PROT_WRITE: i32 = 0x2;
const MAP_SHARED: i32 = 0x1;
const MAP_TYPE: i32 = 0x3;
const MAP_ANONYMOUS: i32 = 0x20;
const MAP_FAILED: usize = usize::MAX;
const ALLOCATION_GRANULARITY: u64 = 0x1_0000;

thread_local! {
    static ERRNO: Cell<i32> = const { Cell::new(0) };
}

fn fail(error: i32) -> i32 {
    ERRNO.set(error);
    -1
}

fn error_text(error: i32) -> &'static [u8] {
    match error {
        0 => b"Success\0",
        EIO => b"I/O error\0",
        EBADF => b"Bad file descriptor\0",
        EACCES => b"Permission denied\0",
        EINVAL => b"Invalid argument\0",
        _ => b"Unknown error\0",
    }
}

fn io_errno(error: &std::io::Error) -> i32 {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => EACCES,
        std::io::ErrorKind::InvalidInput => EINVAL,
        _ => EIO,
    }
}

unsafe extern "sysv64" fn errno_location() -> *mut i32 {
    ERRNO.with(Cell::as_ptr)
}

unsafe extern "sysv64" fn strerror(error: i32) -> *const c_char {
    error_text(error).as_ptr().cast()
}

unsafe extern "sysv64" fn ftruncate(descriptor: i32, length: i64) -> i32 {
    let Ok(length) = u64::try_from(length) else {
        return fail(EINVAL);
    };
    match files::with(descriptor, |file| file.set_len(length)) {
        None => fail(EBADF),
        Some(Ok(())) => 0,
        Some(Err(error)) => fail(io_errno(&error)),
    }
}

unsafe extern "sysv64" fn mmap(
    _address: *mut c_void,
    length: usize,
    protection: i32,
    flags: i32,
    descriptor: i32,
    offset: i64,
) -> usize {
    let Ok(offset) = u64::try_from(offset) else {
        fail(EINVAL);
        return MAP_FAILED;
    };
    if flags & MAP_TYPE != MAP_SHARED || flags & MAP_ANONYMOUS != 0 || length == 0 {
        fail(EINVAL);
        return MAP_FAILED;
    }
    let writable = protection & PROT_WRITE != 0;
    let mapped = files::with(descriptor, |file| {
        let handle = file.as_raw_handle();
        let page = if writable {
            PAGE_READWRITE
        } else {
            PAGE_READONLY
        };
        let mapping =
            unsafe { CreateFileMappingW(handle, std::ptr::null(), page, 0, 0, std::ptr::null()) };
        if mapping.is_null() {
            return None;
        }
        let start = offset - offset % ALLOCATION_GRANULARITY;
        let skipped = (offset - start) as usize;
        let access = if writable {
            FILE_MAP_WRITE
        } else {
            FILE_MAP_READ
        };
        let view = unsafe {
            MapViewOfFile(
                mapping,
                access,
                (start >> 32) as u32,
                start as u32,
                length + skipped,
            )
        };
        unsafe { CloseHandle(mapping) };
        (!view.Value.is_null()).then(|| view.Value as usize + skipped)
    });
    match mapped {
        None => {
            fail(EBADF);
            MAP_FAILED
        }
        Some(None) => {
            fail(EINVAL);
            MAP_FAILED
        }
        Some(Some(address)) => address,
    }
}

// cite: bionic libc.map.txt#__cxa_atexit, __cxa_finalize
unsafe extern "sysv64" fn cxa_atexit(
    _destructor: *const c_void,
    _argument: *mut c_void,
    _library: *mut c_void,
) -> i32 {
    0
}

unsafe extern "sysv64" fn cxa_finalize(_library: *mut c_void) {}

pub(super) fn symbol(name: &str) -> Option<usize> {
    let function: *const () = match name {
        "__errno" => errno_location as *const (),
        "strerror" => strerror as *const (),
        "ftruncate" => ftruncate as *const (),
        "mmap" => mmap as *const (),
        "__cxa_atexit" => cxa_atexit as *const (),
        "__cxa_finalize" => cxa_finalize as *const (),
        _ => return None,
    };
    Some(function as usize)
}
