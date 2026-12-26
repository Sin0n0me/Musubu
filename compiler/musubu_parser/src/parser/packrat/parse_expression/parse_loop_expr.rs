use crate::{
    errors::ParseError,
    lexer::musubu_keywords::MusubuKeyword,
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use musubu_ast::{ASTNode, Expression, LoopExpr};

impl PackratAndPrattParser {
    // LoopExpression ::= LoopLabel? (
    //                    InfiniteLoopExpression
    //                  | PredicateLoopExpression
    //                  | PredicatePatternLoopExpression
    //                  | IteratorLoopExpression
    //                  | LabelBlockExpression
    //                   )
    pub(super) fn parse_loop_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "LoopExpression");

        let result = match self.tokens.get_keyword() {
            Some(MusubuKeyword::Loop) => self.parse_infinite_loop_expression(),
            Some(MusubuKeyword::While) => self.parse_predicate_loop_expression(),
            Some(MusubuKeyword::For) => self.parse_iterator_loop_expression(),
            _ => Err(ParseError::NotMatch),
        };
        let Ok(result) = result else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node().as_deref().cloned() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Loop(loop_expr) = node else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        self.make_memo_from(key, Expression::Loop(loop_expr))
    }

    // InfiniteLoopExpression ::= `loop` BlockExpression
    fn parse_infinite_loop_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "InfiniteLoopExpression");

        // `loop`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Loop)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        // BlockExpression
        let Ok(result) = self.parse_block_expression() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Expression(body) = node.as_ref().clone() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        self.make_memo_from(key, LoopExpr::Loop { body })
    }

    // PredicateLoopExpression ::= `while` Expression BlockExpression
    fn parse_predicate_loop_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "PredicateLoopExpression");

        // `while`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::While)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        // Expression
        let Ok(result) = self.parse_condition_expression() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Expression(condition) = node.as_ref().clone() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        // BlockExpression
        let Ok(result) = self.parse_block_expression() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Expression(body) = node.as_ref().clone() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        self.make_memo_from(key, LoopExpr::While { body, condition })
    }

    // IteratorLoopExpression ::= `for` Pattern `in` BlockExpression
    fn parse_iterator_loop_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "IteratorLoopExpression");

        // `for`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::For)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        // Pattern
        let Ok(ASTNode::Pattern(pattern)) = self.get_node(Self::parse_pattern).as_deref().cloned()
        else {
            return self.make_memo_from_result(
                key,
                Err(ParseError::Expected {
                    rule: "a binding pattern after `for`",
                }),
            );
        };

        // `in`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::In)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        // Expression
        // except struct expression
        let Ok(iterator) = self.get_expr(Self::parse_condition_expression) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        // Block
        let Ok(body) = self.get_expr(Self::parse_block_expression) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        self.make_memo_from(
            key,
            LoopExpr::For {
                pattern: pattern.clone(),
                iterator,
                body,
            },
        )
    }
}
