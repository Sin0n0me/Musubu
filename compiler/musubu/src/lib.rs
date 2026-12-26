#![no_std]

extern crate alloc;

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
