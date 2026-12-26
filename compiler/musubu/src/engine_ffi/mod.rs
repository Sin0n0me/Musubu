mod compilation;
mod diagnostic;
mod lifecycle;

pub use compilation::{compile, compile_with_filename};
pub use diagnostic::{get_compile_error, get_runtime_error};
pub use lifecycle::{init, set_execution_limits, uninit};
