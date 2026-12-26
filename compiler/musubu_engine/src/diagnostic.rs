use alloc::{format, string::String};
use core::fmt::Write;
use musubu_cache::Cache;
use musubu_span::source::{SourcePosition, boundary, display_width, expand_tabs};
use musubu_vm::{TraceFrame, errors::VMError};

pub(super) fn render(
    cache: &Cache,
    filename: &str,
    source: &str,
    error: &VMError,
    trace: &[TraceFrame],
) -> String {
    let mut message = format!("error: VM error: {error:?}\n");
    for frame in trace {
        let name = cache
            .get_function_name(frame.function)
            .unwrap_or("<host IR>");
        let _ = writeln!(
            message,
            "  at {name} (function {}, instruction {})",
            frame.function, frame.instruction
        );
        if let Some(Some((start, end))) = cache
            .get_function(&frame.function)
            .and_then(|function| function.source_ranges.get(frame.instruction))
        {
            append_location(&mut message, filename, source, *start, *end);
        }
    }
    message
}

fn append_location(message: &mut String, filename: &str, source: &str, start: usize, end: usize) {
    let SourcePosition {
        offset: start,
        line_start,
        line,
        column,
    } = SourcePosition::at(source, start);
    let line_end = source[start..]
        .find('\n')
        .map_or(source.len(), |i| start + i);
    let end = boundary(source, end.max(start).min(line_end));
    let padding = display_width(&source[line_start..start]);
    let width = display_width(&source[start..end]).max(1);
    let code = expand_tabs(source[line_start..line_end].trim_end_matches('\r'));
    let gutter = line.to_string().len();
    let _ = writeln!(
        message,
        "   --> {filename}:{line}:{column}\n{space:>gutter$} |\n{line} | {code}\n{space:>gutter$} | {pad}{caret}\n{space:>gutter$} |",
        space = "",
        pad = " ".repeat(padding),
        caret = "^".repeat(width)
    );
}

use alloc::string::ToString;
