//! Borrowed lexemes for direct consumption by the parser. No intermediate token list.
use crate::errors::TokenizeError;

pub struct Scanner<'a> {
    source: &'a str,
    offset: usize,
    after_dot: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lexeme<'a> {
    pub start: usize,
    pub end: usize,
    pub kind: Kind<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Kind<'a> {
    Identifier(&'a str),
    Operator(&'a str),
    Number {
        significand: &'a str,
        exponent: Option<(bool, &'a str)>,
        suffix: Option<&'a str>,
    },
}

impl<'a> Scanner<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            offset: 0,
            after_dot: false,
        }
    }

    fn remaining(&self) -> &'a str {
        &self.source[self.offset..]
    }

    fn take_while(&mut self, condition: impl Fn(char) -> bool) -> &'a str {
        let start = self.offset;
        for c in self.remaining().chars().take_while(|&c| condition(c)) {
            self.offset += c.len_utf8();
        }
        &self.source[start..self.offset]
    }

    fn operator(&mut self) -> &'a str {
        let text = self.remaining();
        // Operators are ASCII. Test three bytes before two to retain longest matches.
        let len = match text.as_bytes() {
            [b'>', b'>', b'=', ..] | [b'<', b'<', b'=', ..] | [b'.', b'.', b'.' | b'=', ..] => 3,
            [
                b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^' | b'=' | b'!' | b'<' | b'>',
                b'=',
                ..,
            ]
            | [b'&', b'&', ..]
            | [b'|', b'|', ..]
            | [b'.', b'.', ..]
            | [b'<', b'-', ..]
            | [b'-' | b'=', b'>', ..]
            | [b':', b':', ..] => 2,
            _ => 1,
        };
        self.offset += len;
        &text[..len]
    }

    fn number(&mut self, start: usize) -> Result<Kind<'a>, TokenizeError> {
        let digit = |c: char| c.is_ascii_digit() || c == '_';
        let integer = self.take_while(digit);
        // Tuple fields in t.0.1 must stay separate even though 0.1 is a float elsewhere.
        if self.after_dot {
            return Ok(Kind::Number {
                significand: integer,
                exponent: None,
                suffix: None,
            });
        }
        if self.remaining() == ".." {
            return Err(TokenizeError::InvalidNumber {
                start,
                end: self.offset,
            });
        }
        if self.remaining().starts_with('.') && !self.remaining().starts_with("..") {
            self.offset += 1;
            self.take_while(digit);
        }
        let significand = &self.source[start..self.offset];
        let exponent = if self.remaining().starts_with(['e', 'E']) {
            self.offset += 1;
            let positive = !self.remaining().starts_with('-');
            let signed = self.remaining().starts_with(['+', '-']);
            if signed {
                self.offset += 1;
            }
            let digits = self.take_while(digit);
            if !digits.bytes().any(|b| b.is_ascii_digit()) {
                return Err(if signed && self.remaining().starts_with('.') {
                    TokenizeError::InvalidNumber {
                        start,
                        end: self.offset,
                    }
                } else {
                    TokenizeError::InvalidExponent {
                        start,
                        end: self.offset,
                    }
                });
            }
            Some((positive, digits))
        } else {
            None
        };
        let suffix = self
            .remaining()
            .starts_with(char::is_alphabetic)
            .then(|| self.take_while(|c| c.is_alphabetic() || c.is_ascii_digit()));
        Ok(Kind::Number {
            significand,
            exponent,
            suffix,
        })
    }

    pub fn next_lexeme(&mut self) -> Result<Option<Lexeme<'a>>, TokenizeError> {
        self.take_while(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
        let Some(c) = self.remaining().chars().next() else {
            return Ok(None);
        };
        let start = self.offset;
        let kind = if c.is_ascii_digit() {
            self.number(start)?
        } else if c.is_alphabetic() {
            Kind::Identifier(
                self.take_while(|c| c.is_alphabetic() || c.is_ascii_digit() || c == '_'),
            )
        } else if c.is_ascii_punctuation() {
            Kind::Operator(self.operator())
        } else if c.is_ascii_whitespace() {
            return Err(TokenizeError::UnusableWhitespace { c, position: start });
        } else {
            return Err(TokenizeError::InvalidCharacters { c, position: start });
        };
        self.after_dot = kind == Kind::Operator(".");
        Ok(Some(Lexeme {
            start,
            end: self.offset,
            kind,
        }))
    }
}
