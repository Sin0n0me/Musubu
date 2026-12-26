// A failed alternative must remain a failure when revisited during backtracking.
macro_rules! rule_key {
    ($parser:expr, $rule:literal) => {{
        let key = $parser.make_key($rule);
        if let Some(cached) = $parser.get_memo(&key) {
            return match cached {
                crate::parser::packrat::MemoResult::Match { .. } => Ok(cached),
                _ => Err(ParseError::NotMatch),
            };
        }
        key
    }};
}

mod control;
mod parse_loop_expr;
mod parse_path;
mod statements;

use crate::{
    errors::ParseError,
    lexer::{
        musubu_keywords::MusubuKeyword,
        token::{MusubuOperator, MusubuTokenKind},
    },
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use alloc::{rc::Rc, vec::Vec};
use musubu_ast::{ASTNode, Expression, Literal};
use musubu_span::Spanned;

impl PackratAndPrattParser {
    pub(super) fn parse_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "Expression");
        let result = self.pratt_parse(0);
        self.make_memo_from_result(key, result)
    }

    pub(super) fn parse_primary_expression(&mut self) -> ParseResult {
        use MusubuKeyword as K;
        use MusubuTokenKind as T;
        match &self.tokens.get().ok_or(ParseError::NotMatch)?.token_kind {
            T::Literal(_) | T::Keyword(K::True | K::False) => self.parse_literal_expression(),
            T::Identifier(_) | T::Operator(MusubuOperator::Path) => self.parse_path_expression(),
            T::Keyword(K::Continue) => self.parse_continue_expression(),
            T::Keyword(K::Break) => self.parse_break_expression(),
            T::Keyword(K::Return) => self.parse_return_expression(),
            _ => self.parse_expression_with_block(),
        }
    }

    fn parse_expression_with_block(&mut self) -> ParseResult {
        use MusubuKeyword as K;
        match self.tokens.get_keyword() {
            Some(K::If) => self.parse_if_expression(),
            Some(K::Loop | K::While | K::For) => self.parse_loop_expression(),
            Some(K::Match) => self.parse_match_expression(),
            _ if self.tokens.get_operator() == Some(&MusubuOperator::LeftBrace) => {
                self.parse_block_expression()
            }
            _ => Err(ParseError::NotMatch),
        }
    }

    // LiteralExpression ::= CHAR_LITERAL
    fn parse_literal_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "LiteralExpression");

        let literal = if let Some(literal) = self.tokens.get_literal().cloned() {
            self.tokens.next();
            match literal.into_literal() {
                Ok(literal) => literal,
                Err(err) => return self.make_memo_from_result(key, Err(err)),
            }
        } else if let Some(keyword) = self.tokens.get_keyword().cloned() {
            let literal = match keyword {
                MusubuKeyword::True => Literal::Bool(true),
                MusubuKeyword::False => Literal::Bool(false),
                _ => return self.make_memo_from_result(key, Err(ParseError::NotMatch)),
            };
            self.tokens.next();
            literal
        } else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        let span = self.make_span(&key);
        self.make_memo_from(
            key,
            Expression::Literal(Spanned {
                node: literal,
                span,
            }),
        )
    }

    // PathExpression ::= PathInExpression | QualifiedPathInExpression
    fn parse_path_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "PathExpression");

        // PathInExpression | QualifiedPathInExpression
        let Ok(result) = self.or([
            Self::parse_path_in_expression,
            Self::parse_qualified_path_in_expression,
        ]) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node().as_deref().cloned() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Path(path) = node else {
            unreachable!();
        };

        self.make_memo_from(key, Expression::Path(path))
    }

    // CallParams ::= Expression ( `,` Expression )* `,`?
    pub(super) fn parse_call_params(&mut self) -> ParseResult {
        let key = rule_key!(self, "CallParams");

        if self.tokens.get_operator() == Some(&MusubuOperator::RightParenthesis) {
            return self.make_memo_from_node(key, Rc::new(ASTNode::CallParams(Vec::new())));
        }

        // Expression
        let Ok(expr) = self.get_expr(Self::parse_expression) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        // ( `,` Expression )*
        let params = self.zero_or_more(|parser: &mut Self| -> ParseResult {
            let Some(MusubuOperator::Comma) = parser.tokens.get_operator() else {
                return Err(ParseError::NotMatch);
            };
            parser.tokens.next();
            parser.parse_expression()
        });

        // 変換
        let params = params
            .into_iter()
            .map(|memo| {
                let Some(node) = memo.get_node().as_deref().cloned() else {
                    return Err(ParseError::NotMatch);
                };
                let ASTNode::Expression(expr) = node else {
                    unreachable!();
                };
                Ok(expr)
            })
            .collect::<Result<Vec<_>, _>>();
        let Ok(mut params) = params else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        params.insert(0, expr);

        if let Some(MusubuOperator::Comma) = self.tokens.get_operator() {
            self.tokens.next();
        };

        let node = ASTNode::CallParams(params);
        self.make_memo_from_node(key, Rc::new(node))
    }
}
