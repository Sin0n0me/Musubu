use core::{ffi::c_char, ptr};
use musubu_engine::MusubuEngine;

// Both entry points borrow the engine-owned string until the next mutation.
// A non-null output must be writable even when the engine is null.
unsafe fn diagnostic_bytes(
    engine: *const MusubuEngine,
    length: *mut usize,
    read: fn(&MusubuEngine) -> &str,
) -> *const c_char {
    if length.is_null() {
        return ptr::null();
    }
    let message = unsafe { engine.as_ref() }.map(read).unwrap_or_default();
    unsafe { length.write(message.len()) };
    if message.is_empty() {
        ptr::null()
    } else {
        message.as_ptr().cast()
    }
}

/// Returns UTF-8 diagnostic bytes, excluding any terminator (the buffer is NOT NUL-terminated).
/// The borrowed pointer remains valid until the engine is mutated or destroyed.
/// Returns null and writes zero length when no diagnostic exists or the engine is null.
/// `len` must be a writable pointer; a null `len` returns null.
///
/// # Safety
/// Non-null pointers must be aligned and valid for their types. `len` must not
/// alias the engine. The engine must remain live and unmodified while the
/// returned byte range is read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_compile_error(
    engine: *const MusubuEngine,
    len: *mut usize,
) -> *const c_char {
    unsafe { diagnostic_bytes(engine, len, MusubuEngine::compile_error) }
}

/// Returns borrowed UTF-8 bytes without a NUL terminator. Null means no error.
/// The bytes remain valid until the next FFI operation taking a mutable engine or destruction.
///
/// # Safety
/// Non-null engine must be live. Non-null length must be writable, aligned, and
/// must not alias the engine. Do not mutate the engine while reading the bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_runtime_error(
    engine: *const MusubuEngine,
    length: *mut usize,
) -> *const c_char {
    unsafe { diagnostic_bytes(engine, length, MusubuEngine::runtime_error) }
}
