#![no_std]

extern crate alloc;

mod diagnostic;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use musubu_engine::MusubuEngine;
use musubu_ir_compiler::compile_module;
use musubu_lexer::{errors::TokenizeError, tokenize};
use musubu_parser::parse;
use musubu_resolve::resolve_unordered;

pub fn compile(engine: &mut MusubuEngine, code: &str) -> bool {
    compile_with_filename(engine, "<input>", code)
}

/// `filename` is the caller's display path, preferably relative to its project root.
pub fn compile_with_filename(engine: &mut MusubuEngine, filename: &str, code: &str) -> bool {
    engine.clear_compile_error();
    match build_program(filename, code) {
        Ok(program) => {
            engine.replace_program(program);
            true
        }
        Err(message) => {
            engine.set_compile_error(message);
            false
        }
    }
}

// Resolution allocates IDs. Keep the new cache private until every function is valid.
fn build_program(filename: &str, code: &str) -> Result<MusubuEngine, String> {
    let render =
        |(start, end), message: &str| diagnostic::render(filename, code, start, end, message);
    let tokens = tokenize(code).map_err(|error| {
        let range = match &error {
            TokenizeError::InvalidCharacters { c, position }
            | TokenizeError::UnusableWhitespace { c, position } => {
                (*position, position + c.len_utf8())
            }
            TokenizeError::NotSymbol => (0, 0),
        };
        render(range, &error.to_string())
    })?;
    let ast_items = parse(&tokens).map_err(|error| {
        let range = error.range().unwrap_or((code.len(), code.len()));
        render(range, &error.to_string())
    })?;
    let ast_items = ast_items.iter().map(|ast| ast.as_ref()).collect::<Vec<_>>();
    let mut staged = MusubuEngine::new();
    let allocator = staged.get_cache().get_function_allocator();
    let hir = resolve_unordered("Musubu", "musubu", &ast_items, allocator).map_err(|error| {
        let range = error
            .span()
            .map(|span| (span.start as usize, span.end as usize))
            .unwrap_or((0, 0));
        render(range, &error.to_string())
    })?;
    let functions = compile_module(&hir).map_err(|error| match error.range() {
        Some(range) => render(range, &error.to_string()),
        None => alloc::format!("error: {error}\n   --> {filename}\n"),
    })?;
    for (id, function) in functions {
        staged
            .register_function(id, function)
            .map_err(|error| alloc::format!("error: invalid compiler output: {error:?}\n"))?;
    }
    staged.set_source(filename, code);
    Ok(staged)
}
