#![no_std]

extern crate alloc;

pub mod errors;
mod lexer;
mod parser;

use crate::lexer::stream::{TokenStream, tokenize_located};
use crate::parser::packrat::PackratAndPrattParser;
use alloc::rc::Rc;
use alloc::vec::Vec;
use errors::ParseError;
use musubu_ast::ASTNode;

pub fn parse(source: &str) -> Result<Vec<Rc<ASTNode>>, ParseError> {
    let lexer = tokenize_located(source).map_err(ParseError::TokenStreamError)?;
    PackratAndPrattParser::new(lexer).parse()
}
