use core::error::Error;
use core::fmt::{Display, Formatter, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenizeError {
    NotSymbol,
    InvalidNumber { start: usize, end: usize },
    InvalidExponent { start: usize, end: usize },
    InvalidCharacters { c: char, position: usize },
    UnusableWhitespace { c: char, position: usize },
}

impl Error for TokenizeError {}

impl TokenizeError {
    pub fn range(&self) -> (usize, usize) {
        match *self {
            Self::InvalidNumber { start, end } | Self::InvalidExponent { start, end } => {
                (start, end)
            }
            Self::InvalidCharacters { c, position } | Self::UnusableWhitespace { c, position } => {
                (position, position + c.len_utf8())
            }
            Self::NotSymbol => (0, 0),
        }
    }
}

impl Display for TokenizeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::InvalidNumber { .. } => write!(f, "invalid numeric literal"),
            Self::InvalidExponent { .. } => write!(f, "invalid floating-point exponent"),
            TokenizeError::InvalidCharacters { c, position: _ } => {
                write!(f, "invalid character {c:?}")
            }
            TokenizeError::UnusableWhitespace { c, position: _ } => {
                write!(f, "unsupported whitespace {c:?}")
            }
            TokenizeError::NotSymbol => write!(f, "Not a symbol"),
        }
    }
}
