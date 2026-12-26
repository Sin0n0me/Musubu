use super::{HostValue, MusubuValueHandle, handle, input, text, value, write_result};
use alloc::{format, string::String, vec::Vec};
use core::ffi::c_char;
pub use musubu_engine::FunctionToken as MusubuFunctionToken;
use musubu_engine::MusubuEngine;
use musubu_primitive::{ToPrimitiveType, Value};

unsafe fn borrowed_children<'a>(
    values: *const *const MusubuValueHandle,
    count: usize,
) -> Result<Vec<&'a HostValue>, String> {
    unsafe { input(values, count) }?
        .iter()
        .map(|value| unsafe { handle(*value) })
        .collect()
}

fn resolve_function(engine: &MusubuEngine, name: &str) -> Result<usize, String> {
    engine
        .get_function_id(&format!("musubu::{name}"))
        .ok_or_else(|| format!("undefined function `{name}`"))
}

fn execute(
    engine: &MusubuEngine,
    id: usize,
    name: Option<&str>,
    args: &[&HostValue],
) -> Result<HostValue, String> {
    let function = engine
        .get_function(id)
        .ok_or_else(|| format!("undefined function ID {id}"))?;
    if !value::supported(&function.return_type)
        || function.parameters.iter().any(|ty| !value::supported(ty))
    {
        return Err(String::from(
            "unsupported FFI signature: expected scalar, enum, vec or mat types",
        ));
    }
    if args.len() != function.parameters.len() {
        let label = match name {
            Some(name) => format!("`{name}`"),
            None => format!("ID {id}"),
        };
        return Err(format!(
            "function {label} expects {} arguments, found {}",
            function.parameters.len(),
            args.len()
        ));
    }
    let args = args
        .iter()
        .zip(&function.parameters)
        .enumerate()
        .map(|(i, (arg, ty))| {
            arg.to_runtime(ty)
                .map_err(|error| format!("argument {i}: {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let result = engine
        .run_function_diagnostic(id, args)?
        .unwrap_or(Value::Unit);
    if result.to_type() != function.return_type {
        return Err(String::from(
            "VM return type does not match the declared return type",
        ));
    }
    HostValue::from_runtime(result)
}

/// Calls a function with borrowed input handles and returns a new owned handle.
/// # Safety
/// Same contract as value_create_scalar. name is a UTF-8 byte range, arguments
/// contains count live handle pointers (may be null for zero). No handles are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call_function_value(
    engine: *mut MusubuEngine,
    name: *const c_char,
    name_length: usize,
    arguments: *const *const MusubuValueHandle,
    count: usize,
    output: *mut *mut MusubuValueHandle,
) -> bool {
    unsafe {
        write_result(engine, output, |engine| {
            let name = text(name, name_length)?;
            let result = execute(
                engine,
                resolve_function(engine, name)?,
                Some(name),
                &borrowed_children(arguments, count)?,
            )?;
            Ok(MusubuValueHandle::owned(result))
        })
    }
}

/// Resolves a source function name once for repeated calls by ID.
/// IDs are engine-local; resolve again after any compilation attempt.
/// # Safety
/// Same contract as value_create_scalar. name contains name_length UTF-8 bytes.
/// output must point to writable usize storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_function_id(
    engine: *mut MusubuEngine,
    name: *const c_char,
    name_length: usize,
    output: *mut usize,
) -> bool {
    unsafe {
        write_result(engine, output, |engine| {
            resolve_function(engine, text(name, name_length)?)
        })
    }
}

/// Calls a resolved function without string construction or name lookup.
/// IDs must be obtained from this engine since its last compilation attempt.
/// # Safety
/// Same pointer and ownership contract as call_function_value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call_function_value_by_id(
    engine: *mut MusubuEngine,
    function_id: usize,
    arguments: *const *const MusubuValueHandle,
    count: usize,
    output: *mut *mut MusubuValueHandle,
) -> bool {
    unsafe {
        write_result(engine, output, |engine| {
            let result = execute(
                engine,
                function_id,
                None,
                &borrowed_children(arguments, count)?,
            )?;
            Ok(MusubuValueHandle::owned(result))
        })
    }
}

/// Resolves a name into an engine- and revision-specific token.
/// # Safety
/// Same contract as get_function_id, with writable MusubuFunctionToken output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_function_token(
    engine: *mut MusubuEngine,
    name: *const c_char,
    name_length: usize,
    output: *mut MusubuFunctionToken,
) -> bool {
    unsafe {
        write_result(engine, output, |engine| {
            let name = text(name, name_length)?;
            engine
                .get_function_token(&format!("musubu::{name}"))
                .ok_or_else(|| format!("undefined function `{name}`"))
        })
    }
}

/// Checks a token without executing its function or modifying diagnostics.
/// Null pointers, foreign tokens and replaced programs return false.
/// # Safety
/// Non-null pointers must be live, aligned and initialized. The engine must not
/// be mutated or freed during this call. Validation does not extend token lifetime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn is_function_token_valid(
    engine: *const MusubuEngine,
    token: *const MusubuFunctionToken,
) -> bool {
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return false;
    };
    let Some(token) = (unsafe { token.as_ref() }) else {
        return false;
    };
    engine.token_function(*token).is_some()
}

/// Calls a function token, rejecting other engines and replaced programs.
/// # Safety
/// Same contract as call_function_value. token must point to an initialized token.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call_function_value_by_token(
    engine: *mut MusubuEngine,
    token: *const MusubuFunctionToken,
    arguments: *const *const MusubuValueHandle,
    count: usize,
    output: *mut *mut MusubuValueHandle,
) -> bool {
    unsafe {
        write_result(engine, output, |engine| {
            let token = token
                .as_ref()
                .ok_or_else(|| String::from("token must not be null"))?;
            let id = engine
                .token_function(*token)
                .ok_or_else(|| String::from("stale or foreign function token"))?;
            let result = execute(engine, id, None, &borrowed_children(arguments, count)?)?;
            Ok(MusubuValueHandle::owned(result))
        })
    }
}
