use super::MemoResult;
use crate::{
    errors::ParseError,
    lexer::token::MusubuOperator,
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use alloc::rc::Rc;
use musubu_ast::{ASTNode, AssignOperator, Expression, NodeMaker};
use musubu_primitive::{BinaryOperator, ComparisonOperator, LogicalOperator, UnaryOperator};
use musubu_span::{Span, SpannedBox};

impl PackratAndPrattParser {
    // Pratt Parsing
    // メモ化はしない
    pub(in crate::parser) fn pratt_parse(&mut self, min_bp: u16) -> ParseResult {
        self.nested(|parser| parser.pratt_inner(min_bp))
    }

    fn pratt_inner(&mut self, min_bp: u16) -> ParseResult {
        let key = self.make_key("<Pratt>");

        // 前置演算子or式
        let mut lhs = self.expr_or_prefix_op()?;

        // Parentheses can join multiple iterative chains into one recursive AST.
        let mut depth = left_depth(&lhs);
        loop {
            if depth > MAX_CHAIN {
                return Err(self.nesting_error());
            }
            depth += 1;
            if let Some(member) = self.parse_struct_member(&lhs, min_bp, &key)? {
                lhs = member;
                continue;
            }
            let Some(op) = self.tokens.get_operator().cloned() else {
                break;
            };

            // 後置演算子
            if let Some(left_bp) = op.get_postfix_binding_power() {
                if left_bp < min_bp {
                    break;
                }
                self.tokens.next();

                lhs = if let Some(pair) = op.counterpart_of() {
                    // 中身だけを判断
                    let allowed = self.allow_struct_literal;
                    self.allow_struct_literal = true;
                    let result = self.postfix_pair_inside(&op);
                    self.allow_struct_literal = allowed;
                    let rhs = result?;
                    if Some(&pair) != self.tokens.get_operator() {
                        return Err(ParseError::NotMatch);
                    }
                    self.tokens.next();

                    let span = self.make_span(&key);
                    make_ast_from_operator(span, &op, Some(lhs), None, Some(rhs))?
                } else {
                    return Err(ParseError::Unsupported {
                        feature: "postfix `?`",
                    });
                };
                continue;
            }

            // 中置演算子
            if let Some((left_bp, right_bp)) = op.get_infix_binding_power() {
                if left_bp < min_bp {
                    break;
                }
                self.tokens.next();

                lhs = if let Some(pair) = op.counterpart_of() {
                    let Some(mhs) = self.pratt_parse(0)?.get_node() else {
                        return Err(ParseError::UnexpectedAST);
                    };
                    if Some(&pair) != self.tokens.get_operator() {
                        return Err(ParseError::NotMatch);
                    }
                    self.tokens.next();

                    let Some(rhs) = self.pratt_parse(right_bp)?.get_node() else {
                        return Err(ParseError::UnexpectedAST);
                    };

                    let span = self.make_span(&key);
                    make_ast_from_operator(span, &op, Some(lhs), Some(mhs), Some(rhs))?
                } else {
                    let Some(rhs) = self.pratt_parse(right_bp)?.get_node() else {
                        return Err(ParseError::UnexpectedAST);
                    };
                    let span = self.make_span(&key);

                    make_ast_from_operator(span, &op, Some(lhs), None, Some(rhs))?
                };

                continue;
            }

            break;
        }

        Ok(MemoResult::from_node(lhs, self.tokens.get_position()))
    }

    fn expr_or_prefix_op(&mut self) -> Result<Rc<ASTNode>, ParseError> {
        if self.tokens.get_operator() == Some(&MusubuOperator::LeftBrace) {
            return self
                .parse_primary_expression()?
                .get_node()
                .ok_or(ParseError::NotMatch);
        }
        if self.tokens.get_operator() == Some(&MusubuOperator::LeftParenthesis) {
            return self.parse_tuple_expression();
        }
        if self.tokens.get_operator() == Some(&MusubuOperator::LeftBrackets) {
            return self
                .parse_array_expression()?
                .get_node()
                .ok_or(ParseError::UnexpectedAST);
        }
        let Some(op) = self.tokens.get_operator() else {
            return self
                .parse_primary_expression()?
                .get_node()
                .ok_or(ParseError::NotMatch);
        };

        // ペア
        if let Some(pair) = op.counterpart_of() {
            self.tokens.next();
            let allowed = self.allow_struct_literal;
            self.allow_struct_literal = true;
            let result = self.pratt_parse(0);
            self.allow_struct_literal = allowed;
            let lhs = result?.get_node();
            if self.tokens.get_operator() != Some(&pair) {
                return Err(ParseError::Expected {
                    rule: "a closing delimiter",
                });
            }
            self.tokens.next();
            return lhs.ok_or(ParseError::NotMatch);
        }

        let Some(power) = op.get_prefix_binding_power() else {
            return Err(ParseError::UnexpectedOperator);
        };
        let operator = match op {
            MusubuOperator::Binary(BinaryOperator::Subtract) => UnaryOperator::Negate,
            MusubuOperator::Logical(LogicalOperator::Not) => UnaryOperator::Not,
            _ => return Err(ParseError::UnexpectedOperator),
        };
        let key = self.make_key("UnaryExpression");
        self.tokens.next();
        // Keep the sign on literals so the minimum signed integer can be represented.
        if operator == UnaryOperator::Negate && self.tokens.get_literal().is_some() {
            return self.parse_negative_literal(self.make_span(&key).start);
        }
        let operand = self.get_expr(|parser| parser.pratt_parse(power))?;
        Ok(Rc::new(
            Expression::Unary { operator, operand }.make_node(self.make_span(&key)),
        ))
    }

    fn parse_negative_literal(&mut self, start: u32) -> Result<Rc<ASTNode>, ParseError> {
        let literal = self
            .tokens
            .get_literal()
            .cloned()
            .ok_or(ParseError::UnexpectedEof)?;
        let end = self.tokens.token_end(self.tokens.get_position());
        self.tokens.next();
        let mut literal = literal.into_literal()?;
        match &mut literal {
            musubu_ast::Literal::Integer { value, .. }
            | musubu_ast::Literal::Float { value, .. } => value.insert(0, '-'),
            _ => return Err(ParseError::UnexpectedOperator),
        }
        Ok(Rc::new(literal.make_node(Span {
            file_id: 0,
            start,
            end: end as u32,
        })))
    }

    fn postfix_pair_inside(&mut self, left_op: &MusubuOperator) -> Result<Rc<ASTNode>, ParseError> {
        match left_op {
            MusubuOperator::LeftParenthesis => self
                .parse_call_params()?
                .get_node()
                .ok_or(ParseError::NotMatch),

            _ => self.pratt_parse(0)?.get_node().ok_or(ParseError::NotMatch),
        }
    }
}

const MAX_CHAIN: usize = 64;

fn left_depth(node: &ASTNode) -> usize {
    let ASTNode::Expression(expr) = node else {
        return 0;
    };
    let mut expr = expr.node.as_ref();
    for depth in 0..=MAX_CHAIN {
        expr = match expr {
            Expression::FieldAccess { parent, .. } | Expression::Index { parent, .. } => {
                &parent.node
            }
            Expression::Call { function, .. } => &function.node,
            Expression::Binary { left, .. }
            | Expression::Comparison { left, .. }
            | Expression::Logical { left, .. }
            | Expression::Assign { left, .. } => &left.node,
            Expression::Range { start, .. } => &start.node,
            Expression::Unary { operand, .. } => &operand.node,
            _ => return depth,
        };
    }
    MAX_CHAIN + 1
}

fn make_ast_from_operator(
    span: Span,
    op: &MusubuOperator,
    lhs: Option<Rc<ASTNode>>,
    mhs: Option<Rc<ASTNode>>,
    rhs: Option<Rc<ASTNode>>,
) -> Result<Rc<ASTNode>, ParseError> {
    // ()など特殊な文
    if op == &MusubuOperator::LeftParenthesis {
        return make_brackets_ast(span, lhs, mhs, rhs);
    };

    let convert = |node: Option<Rc<ASTNode>>| -> Option<_> {
        let ASTNode::Expression(expr) = node?.as_ref().clone() else {
            return None;
        };
        Some(expr)
    };
    let lhs = convert(lhs);
    let mhs = convert(mhs);
    let rhs = convert(rhs);

    match [lhs, mhs, rhs] {
        [Some(_), None, None] => Err(ParseError::Unsupported {
            feature: "postfix operators",
        }),
        [None, None, Some(_)] => Err(ParseError::Unsupported {
            feature: "unary operators",
        }),
        [Some(lhs), None, Some(rhs)] => match op {
            MusubuOperator::LeftBrackets => Ok(Rc::new(
                Expression::Index {
                    parent: lhs,
                    index: rhs,
                }
                .make_node(span),
            )),
            MusubuOperator::Binary(op) => make_binary_op_ast(span, op, lhs, rhs),
            MusubuOperator::Assign(op) => make_assign_op_ast(span, op, lhs, rhs),
            MusubuOperator::Comparison(op) => make_comparison_op_ast(span, op, lhs, rhs),
            MusubuOperator::Logical(op) => make_logical_op_ast(span, op, lhs, rhs),
            MusubuOperator::DotDot | MusubuOperator::DotDotEqual => Ok(Rc::new(
                Expression::Range {
                    start: lhs,
                    end: rhs,
                    inclusive: matches!(op, MusubuOperator::DotDotEqual),
                }
                .make_node(span),
            )),
            _ => Err(ParseError::NotMatch),
        },
        [Some(_), Some(_), Some(_)] => Err(ParseError::Unsupported {
            feature: "ternary operators",
        }),
        _ => Err(ParseError::UnexpectedAST),
    }
}

fn make_binary_op_ast(
    span: Span,
    operator: &BinaryOperator,
    left: SpannedBox<Expression>,
    right: SpannedBox<Expression>,
) -> Result<Rc<ASTNode>, ParseError> {
    Ok(Rc::new(
        Expression::Binary {
            operator: operator.clone(),
            left,
            right,
        }
        .make_node(span),
    ))
}

fn make_assign_op_ast(
    span: Span,
    operator: &AssignOperator,
    left: SpannedBox<Expression>,
    right: SpannedBox<Expression>,
) -> Result<Rc<ASTNode>, ParseError> {
    Ok(Rc::new(
        Expression::Assign {
            operator: operator.clone(),
            left,
            right,
        }
        .make_node(span),
    ))
}

fn make_comparison_op_ast(
    span: Span,
    operator: &ComparisonOperator,
    left: SpannedBox<Expression>,
    right: SpannedBox<Expression>,
) -> Result<Rc<ASTNode>, ParseError> {
    Ok(Rc::new(
        Expression::Comparison {
            operator: operator.clone(),
            left,
            right,
        }
        .make_node(span),
    ))
}

fn make_logical_op_ast(
    span: Span,
    operator: &LogicalOperator,
    left: SpannedBox<Expression>,
    right: SpannedBox<Expression>,
) -> Result<Rc<ASTNode>, ParseError> {
    Ok(Rc::new(
        Expression::Logical {
            operator: operator.clone(),
            left,
            right,
        }
        .make_node(span),
    ))
}

fn make_brackets_ast(
    span: Span,
    lhs: Option<Rc<ASTNode>>,
    mhs: Option<Rc<ASTNode>>,
    rhs: Option<Rc<ASTNode>>,
) -> Result<Rc<ASTNode>, ParseError> {
    let lhs = lhs.as_deref().cloned();
    let mhs = mhs.as_deref().cloned();
    let rhs = rhs.as_deref().cloned();

    let node = match [lhs, mhs, rhs] {
        [
            Some(ASTNode::Expression(function)),
            None,
            Some(ASTNode::CallParams(arguments)),
        ] => Expression::Call {
            function,
            arguments,
        }
        .make_node(span),
        _ => return Err(ParseError::UnexpectedAST),
    };

    Ok(Rc::new(node))
}
