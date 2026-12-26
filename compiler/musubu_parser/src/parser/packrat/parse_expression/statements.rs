use super::*;
use alloc::vec;
use musubu_ast::{AssignOperator, Statement};

impl PackratAndPrattParser {
    // BlockExpression ::= `{` Statements? `}`
    pub(in crate::parser::packrat) fn parse_block_expression(&mut self) -> ParseResult {
        self.nested(Self::parse_block_inner)
    }

    fn parse_block_inner(&mut self) -> ParseResult {
        let key = rule_key!(self, "BlockExpression");

        // `{`
        let Some(MusubuOperator::LeftBrace) = self.tokens.get_operator() else {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`{`" }));
        };
        self.tokens.next();

        // Statements?
        let statements = self
            .option(Self::parse_statements)
            .and_then(|memo| memo.get_node())
            .map(|node| {
                let ASTNode::Statements(statements) = node.as_ref().clone() else {
                    return Err(ParseError::UnexpectedAST);
                };
                Ok(statements)
            })
            .transpose()?
            .unwrap_or_default();

        // `}`
        let Some(MusubuOperator::RightBrace) = self.tokens.get_operator() else {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`}`" }));
        };
        self.tokens.next();

        self.make_memo_from(key, Expression::Block(statements))
    }

    // Statements ::= Statement+
    //              | Statement+ ExpressionWithoutBlock
    //              | ExpressionWithoutBlock
    fn parse_statements(&mut self) -> ParseResult {
        let key = rule_key!(self, "Statements");

        // Statement+
        let mut statements = vec![];
        if let Ok(list) = self.one_or_more(Self::parse_statement) {
            for memo in list {
                let Some(node) = memo.get_node() else {
                    return self.make_memo_from_result(key, Err(ParseError::NotMatch));
                };
                let ASTNode::Statement(statement) = node.as_ref() else {
                    return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
                };
                statements.push(statement.clone());
            }
        }

        // ExpressionWithoutBlock
        if let Some(node) = self
            .option(Self::parse_expression)
            .and_then(|memo| memo.get_node())
        {
            let ASTNode::Expression(expr) = node.as_ref().clone() else {
                return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
            };
            let span = expr.span;
            statements.push(Spanned {
                node: Statement::Expression(expr),
                span,
            });
        }

        if statements.is_empty() {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }

        self.make_memo_from_node(key, Rc::new(ASTNode::Statements(statements)))
    }

    // Statement ::= `;` | Item | LetStatement | ExpressionStatement
    fn parse_statement(&mut self) -> ParseResult {
        let key = rule_key!(self, "Statement");

        // `;` | Item | LetStatement | ExpressionStatement
        let result = self.or([
            |parser: &mut Self| -> ParseResult {
                let key = parser.make_key(";");
                let Some(MusubuOperator::Semicolon) = parser.tokens.get_operator() else {
                    return Err(ParseError::NotMatch);
                };
                parser.tokens.next();
                parser.make_memo_from(key, Statement::Semicolon)
            },
            Self::parse_item,
            Self::parse_let_statement,
            Self::parse_expression_statement,
        ]);
        let Ok(Some(node)) = result.map(|memo| memo.get_node().as_deref().cloned()) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let statement = match node {
            ASTNode::Item { item, .. } => Statement::Item(item),
            ASTNode::Expression(expr) => Statement::Expression(expr),
            ASTNode::Statement(statement) => statement.node,
            _ => return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST)),
        };

        self.make_memo_from(key, statement)
    }

    // LetStatement ::= `let` PatternNoTopAlt ( `:` Type )? (`=` Expression )? `;`
    fn parse_let_statement(&mut self) -> ParseResult {
        let key = rule_key!(self, "LetStatement");

        // `let`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Let)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
        self.tokens.next();

        // PatternNoTopAlt
        let Ok(pattern_kind) = self.get_node(Self::parse_pattern_no_top_alt) else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };
        let ASTNode::Pattern(pattern) = pattern_kind.as_ref() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        // ( `:` Type )?
        let variable_type = if let Some(MusubuOperator::Colon) = self.tokens.get_operator() {
            self.tokens.next();
            let Ok(node) = self.get_node(Self::parse_type) else {
                return self.make_memo_from_result(
                    key,
                    Err(ParseError::Expected {
                        rule: "a type after `:`",
                    }),
                );
            };
            let ASTNode::Type(ty) = node.as_ref() else {
                return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
            };
            Some(ty.clone())
        } else {
            None
        };

        // (`=` Expression )?
        let initializer = if let Some(AssignOperator::Assign) = self.tokens.get_assign_operator() {
            self.tokens.next();
            let Ok(node) = self.get_node(Self::parse_expression) else {
                return self.make_memo_from_result(
                    key,
                    Err(ParseError::Expected {
                        rule: "an expression after `=`",
                    }),
                );
            };
            let ASTNode::Expression(expr) = node.as_ref() else {
                return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
            };
            Some(expr.clone())
        } else {
            None
        };

        if self.tokens.get_operator() != Some(&MusubuOperator::Semicolon) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`;`" }));
        }
        self.tokens.next();

        self.make_memo_from(
            key,
            Statement::Let {
                name: pattern.clone(),
                variable_type,
                initializer,
                label: None,
            },
        )
    }

    // ExpressionStatement ::= ExpressionWithoutBlock `;` | ExpressionWithBlock `;`?
    fn parse_expression_statement(&mut self) -> ParseResult {
        let key = rule_key!(self, "ExpressionStatement");

        let result = self.or([
            // ExpressionWithoutBlock `;`
            |parser: &mut Self| -> ParseResult {
                let result = parser.parse_expression()?;
                let Some(MusubuOperator::Semicolon) = parser.tokens.get_operator() else {
                    return Err(ParseError::NotMatch);
                };
                parser.tokens.next();
                Ok(result)
            },
            // ExpressionWithBlock `;`?
            |parser: &mut Self| -> ParseResult {
                let result = parser.parse_expression_with_block()?;
                if let Some(MusubuOperator::Semicolon) = parser.tokens.get_operator() {
                    parser.tokens.next();
                };
                Ok(result)
            },
        ]);

        let Ok(memo) = result else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = memo.get_node() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Expression(expr) = node.as_ref().clone() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        self.make_memo_from(key, Statement::Expression(expr))
    }
}
