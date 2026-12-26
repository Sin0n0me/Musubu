use alloc::boxed::Box;
use alloc::string::ToString;
use core::ptr;
use musubu_engine::MusubuEngine;

/// Sets positive per-call instruction and call-depth limits; zero leaves settings unchanged.
/// # Safety
/// engine must be null or a live, aligned, exclusively accessible engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_execution_limits(
    engine: *mut MusubuEngine,
    instructions: u64,
    call_depth: usize,
) -> bool {
    let Some(engine) = (unsafe { engine.as_mut() }) else {
        return false;
    };
    engine.clear_runtime_error();
    if engine.set_execution_limits(musubu_engine::ExecutionLimits {
        instructions,
        call_depth,
    }) {
        true
    } else {
        engine.set_runtime_error("execution limits must be positive".to_string());
        false
    }
}

/// Creates an engine owned by the caller. Returns false for null output.
///
/// # Safety
/// Non-null output must be aligned and writable for one engine pointer. Release
/// the returned engine exactly once with uninit after all borrows have ended.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn init(output: *mut *mut MusubuEngine) -> bool {
    if output.is_null() {
        return false;
    }

    // Box を生ポインタ化して所有権を FFI 側へ渡す
    let engine = Box::new(MusubuEngine::new());
    let raw = Box::into_raw(engine);
    unsafe {
        ptr::write(output, raw);
    }

    true
}

/// Destroys an engine. Null is a no-op.
///
/// # Safety
/// A non-null engine must have been returned by init and must not have been freed.
/// No references, borrowed diagnostics or concurrent calls may remain in use.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uninit(engine: *mut MusubuEngine) {
    if engine.is_null() {
        return;
    }

    // Boxに戻した時点で所有権をRustに戻す
    unsafe {
        drop(Box::from_raw(engine));
    }
}
