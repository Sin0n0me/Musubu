use crate::{
    errors::TokenStreamParseError,
    lexer::musubu_keywords::MusubuKeyword,
    lexer::token::{FloatLiteral, MusubuLiteral, MusubuOperator, MusubuToken, MusubuTokenKind},
};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use core::str::FromStr;
use musubu_ast::AssignOperator;
use musubu_lexer::{
    errors::TokenizeError,
    scanner::{Kind, Scanner},
};
use musubu_primitive::*;

#[derive(Debug)]
pub(crate) struct TokenStream {
    tokens: Vec<MusubuToken>,
    index: usize,
    source_end: usize,
    furthest: core::cell::Cell<usize>,
}

impl TokenStream {
    fn new(tokens: Vec<MusubuToken>, source_end: usize) -> Self {
        Self {
            tokens,
            index: 0,
            source_end,
            furthest: core::cell::Cell::new(0),
        }
    }

    pub fn furthest(&self) -> usize {
        self.furthest.get()
    }

    pub fn reset_furthest(&self) {
        self.furthest.set(self.index);
    }

    pub fn source_end(&self) -> usize {
        self.source_end
    }

    pub fn token_end(&self, index: usize) -> usize {
        self.tokens
            .get(index)
            .map_or(self.source_end, |token| token.end)
    }

    pub fn set_position(&mut self, position: usize) {
        self.index = position;
    }

    pub fn get_position(&self) -> usize {
        self.index
    }

    pub fn next(&mut self) -> Option<&MusubuToken> {
        let token = self.tokens.get(self.index);
        self.index += 1;
        token
    }

    pub fn get_from_index(&self, index: usize) -> Option<&MusubuToken> {
        self.tokens.get(index)
    }

    pub fn get(&self) -> Option<&MusubuToken> {
        self.furthest.set(self.furthest.get().max(self.index));
        self.tokens.get(self.index)
    }

    pub fn get_keyword(&self) -> Option<&MusubuKeyword> {
        let token = self.get()?;
        let MusubuTokenKind::Keyword(keyword) = &token.token_kind else {
            return None;
        };
        Some(keyword)
    }

    pub fn get_literal(&self) -> Option<&MusubuLiteral> {
        let token = self.get()?;
        let MusubuTokenKind::Literal(literal) = &token.token_kind else {
            return None;
        };
        Some(literal)
    }

    pub fn get_identifier(&self) -> Option<&str> {
        let token = self.get()?;
        let MusubuTokenKind::Identifier(ident) = &token.token_kind else {
            return None;
        };
        Some(ident)
    }

    pub fn get_operator(&self) -> Option<&MusubuOperator> {
        let token = self.get()?;
        let MusubuTokenKind::Operator(op) = &token.token_kind else {
            return None;
        };
        Some(op)
    }

    pub fn get_binary_operator(&self) -> Option<&BinaryOperator> {
        let MusubuOperator::Binary(op) = self.get_operator()? else {
            return None;
        };
        Some(op)
    }

    pub fn get_assign_operator(&self) -> Option<&AssignOperator> {
        let MusubuOperator::Assign(op) = self.get_operator()? else {
            return None;
        };
        Some(op)
    }

    pub fn get_comparison_operator(&self) -> Option<&ComparisonOperator> {
        let MusubuOperator::Comparison(op) = self.get_operator()? else {
            return None;
        };
        Some(op)
    }
}

pub(crate) fn tokenize_located(source: &str) -> Result<TokenStream, TokenStreamParseError> {
    let mut scanner = Scanner::new(source);
    let mut tokens = Vec::new();
    while let Some(token) = scanner.next_lexeme().map_err(located_error)? {
        let token_kind = match token.kind {
            Kind::Identifier(name) => match MusubuKeyword::from_str(name) {
                Ok(keyword) => MusubuTokenKind::Keyword(keyword),
                Err(_) => MusubuTokenKind::Identifier(name.to_string()),
            },
            Kind::Operator(text) => MusubuTokenKind::Operator(operator(text).ok_or_else(|| {
                TokenStreamParseError::Located {
                    start: token.start,
                    end: token.end,
                    error: alloc::boxed::Box::new(TokenStreamParseError::InvalidOperator),
                }
            })?),
            Kind::Number {
                significand,
                exponent,
                suffix,
            } => MusubuTokenKind::Literal(number(
                significand.to_string(),
                exponent,
                suffix.map(String::from),
            )),
        };
        tokens.push(MusubuToken {
            token_kind,
            position: token.start,
            end: token.end,
        });
    }
    Ok(TokenStream::new(tokens, source.len()))
}

fn located_error(error: TokenizeError) -> TokenStreamParseError {
    let (start, end) = error.range();
    let error = match error {
        TokenizeError::InvalidNumber { .. } => TokenStreamParseError::InvalidNumber,
        TokenizeError::InvalidExponent { .. } => TokenStreamParseError::InvalidFloatExponent,
        other => TokenStreamParseError::Source(other),
    };
    TokenStreamParseError::Located {
        start,
        end,
        error: alloc::boxed::Box::new(error),
    }
}

fn number(value: String, exponent: Option<(bool, &str)>, suffix: Option<String>) -> MusubuLiteral {
    if let Some((is_plus_exponent, exponent)) = exponent {
        MusubuLiteral::Float(FloatLiteral::Exponent {
            is_plus_exponent,
            significand: value,
            exponent: exponent.to_string(),
            suffix,
        })
    } else if value.contains('.') {
        MusubuLiteral::Float(FloatLiteral::Float { value, suffix })
    } else {
        MusubuLiteral::Integer { value, suffix }
    }
}

fn operator(text: &str) -> Option<MusubuOperator> {
    Some(match text {
        ">>=" => MusubuOperator::Assign(AssignOperator::RightShiftAssign),
        "<<=" => MusubuOperator::Assign(AssignOperator::LeftShiftAssign),
        "..." => MusubuOperator::DotDotDot,
        "..=" => MusubuOperator::DotDotEqual,
        "+=" => MusubuOperator::Assign(AssignOperator::AddAssign),
        "-=" => MusubuOperator::Assign(AssignOperator::SubAssign),
        "*=" => MusubuOperator::Assign(AssignOperator::MulAssign),
        "/=" => MusubuOperator::Assign(AssignOperator::DivAssign),
        "%=" => MusubuOperator::Assign(AssignOperator::ModAssign),
        "&=" => MusubuOperator::Assign(AssignOperator::AndAssign),
        "|=" => MusubuOperator::Assign(AssignOperator::OrAssign),
        "^=" => MusubuOperator::Assign(AssignOperator::XorAssign),
        "&&" => MusubuOperator::Logical(LogicalOperator::And),
        "||" => MusubuOperator::Logical(LogicalOperator::Or),
        "==" => MusubuOperator::Comparison(ComparisonOperator::Equal),
        "!=" => MusubuOperator::Comparison(ComparisonOperator::NotEqual),
        "<=" => MusubuOperator::Comparison(ComparisonOperator::LessThanEqual),
        ">=" => MusubuOperator::Comparison(ComparisonOperator::GreaterThanEqual),
        ".." => MusubuOperator::DotDot,
        "<-" => MusubuOperator::LeftArrow,
        "->" => MusubuOperator::RightArrow,
        "=>" => MusubuOperator::FatArrow,
        "::" => MusubuOperator::Path,
        "+" => MusubuOperator::Binary(BinaryOperator::Addition),
        "-" => MusubuOperator::Binary(BinaryOperator::Subtract),
        "*" => MusubuOperator::Binary(BinaryOperator::Multiply),
        "/" => MusubuOperator::Binary(BinaryOperator::Divide),
        "%" => MusubuOperator::Binary(BinaryOperator::Modulo),
        "&" => MusubuOperator::Binary(BinaryOperator::And),
        "|" => MusubuOperator::Binary(BinaryOperator::Or),
        "^" => MusubuOperator::Binary(BinaryOperator::Xor),
        "=" => MusubuOperator::Assign(AssignOperator::Assign),
        "!" => MusubuOperator::Logical(LogicalOperator::Not),
        ">" => MusubuOperator::Comparison(ComparisonOperator::GreaterThan),
        "<" => MusubuOperator::Comparison(ComparisonOperator::LessThan),
        "?" => MusubuOperator::Question,
        "." => MusubuOperator::Dot,
        "(" => MusubuOperator::LeftParenthesis,
        ")" => MusubuOperator::RightParenthesis,
        "[" => MusubuOperator::LeftBrackets,
        "]" => MusubuOperator::RightBrackets,
        "{" => MusubuOperator::LeftBrace,
        "}" => MusubuOperator::RightBrace,
        ";" => MusubuOperator::Semicolon,
        "," => MusubuOperator::Comma,
        ":" => MusubuOperator::Colon,
        "@" => MusubuOperator::At,
        "_" => MusubuOperator::Underscore,
        _ => return None,
    })
}
