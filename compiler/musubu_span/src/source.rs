//! Source coordinates and tab expansion used by diagnostic renderers.

use alloc::string::String;

const TAB_SPACES: &str = "    ";

/// Largest UTF-8 boundary at or before the requested byte offset.
pub fn boundary(source: &str, offset: usize) -> usize {
    let mut offset = offset.min(source.len());
    while !source.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

pub struct SourcePosition {
    pub offset: usize,
    pub line_start: usize,
    pub line: usize,
    pub column: usize,
}

impl SourcePosition {
    pub fn at(source: &str, offset: usize) -> Self {
        let offset = boundary(source, offset);
        let prefix = &source[..offset];
        let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
        // Line = preceding newlines + 1; column = preceding Unicode scalars on this line + 1.
        Self {
            offset,
            line_start,
            line: prefix.bytes().filter(|&b| b == b'\n').count() + 1,
            column: prefix[line_start..].chars().count() + 1,
        }
    }
}

pub fn expand_tabs(text: &str) -> String {
    text.replace('\t', TAB_SPACES)
}

pub fn display_width(text: &str) -> usize {
    // Each scalar occupies one marker position, except a tab which occupies four.
    text.chars()
        .map(|c| if c == '\t' { TAB_SPACES.len() } else { 1 })
        .sum()
}
