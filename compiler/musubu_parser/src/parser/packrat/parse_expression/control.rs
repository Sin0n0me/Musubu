use super::*;
use musubu_span::SpannedBox;

impl PackratAndPrattParser {
    fn optional_operand(&mut self) -> Option<SpannedBox<Expression>> {
        let node = self.option(Self::parse_expression)?.get_node()?;
        match node.as_ref() {
            ASTNode::Expression(value) => Some(value.clone()),
            _ => None,
        }
    }

    // ContinueExpression ::= `continue` LIFETIME_OR_LABEL?
    pub(super) fn parse_continue_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "ContinueExpression");

        // `continue`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Continue)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        self.make_memo_from(key, Expression::Continue { label: None })
    }

    // BreakExpression ::= `break`
    pub(super) fn parse_break_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "BreakExpression");

        // `break`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Break)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        let expression = self.optional_operand();
        self.make_memo_from(
            key,
            Expression::Break {
                label: None,
                expression,
            },
        )
    }

    // ReturnExpression ::= `return` Expression?
    pub(super) fn parse_return_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "ReturnExpression");

        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Return)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        let expr = self.optional_operand();

        self.make_memo_from(key, Expression::Return(expr))
    }

    // IfExpression ::= `if` Expression BlockExpression ( `else` ( BlockExpression | IfExpression | IfLetExpression ) )?
    pub(super) fn parse_if_expression(&mut self) -> ParseResult {
        let key = rule_key!(self, "IfExpression");

        // `if`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::If)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        // Expression
        // 条件式
        let Ok(condition) = self.get_expr(Self::parse_condition_expression) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        // BlockExpression
        // thenブロック
        let Ok(then_body) = self.get_expr(Self::parse_block_expression) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        // else
        let else_body = if matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Else)) {
            self.tokens.next();

            let branch = if self.tokens.get_keyword() == Some(&MusubuKeyword::If) {
                Self::parse_if_expression
            } else {
                Self::parse_block_expression
            };
            let Ok(expr) = self.get_expr(|parser| parser.nested(branch)) else {
                return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
            };
            Some(expr)
        } else {
            None
        };

        self.make_memo_from(
            key,
            Expression::If {
                condition,
                then_body,
                else_body,
            },
        )
    }
}
