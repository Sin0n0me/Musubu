#![no_std]

extern crate alloc;
extern crate std;

use alloc::string::String;

// Only guard operations that borrow the active engine immutably. Outputs and
// diagnostics are committed by the caller after the operation finishes.
fn runtime_result<T>(
    operation: impl FnOnce() -> Result<T, String> + std::panic::UnwindSafe,
) -> Result<T, String> {
    std::panic::catch_unwind(operation)
        .unwrap_or_else(|_| Err(String::from("error: internal runtime failure")))
}

mod function_ffi;
pub use function_ffi::{MusubuValue, call_function};
mod composite_ffi;
pub use composite_ffi::*;

#[cfg(test)]
mod tests;

mod engine_ffi;
pub use engine_ffi::{
    compile, compile_with_filename, get_compile_error, get_runtime_error, init,
    set_execution_limits, uninit,
};

// 初期化せずに使用する場合
// キャッシュを使用しないので毎回
// 字句解析->構文解析->意味解析->脱糖->命令化
// の流れが発生するので重い
pub extern "C" fn run_script() {}
