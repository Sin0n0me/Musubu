use crate::{
    errors::ParseError,
    lexer::{musubu_keywords::MusubuKeyword, token::MusubuOperator},
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use alloc::{rc::Rc, string::ToString};
use musubu_ast::{ASTNode, FunctionParam, Item, Pattern, Visibility};
use musubu_span::Spanned;

impl PackratAndPrattParser {
    // Function ::= `fn` IDENTIFIER `(` elseFunctionParameters? `)` FunctionReturnType? ( BlockExpression | `;` )
    pub(in crate::parser) fn parse_function(&mut self) -> ParseResult {
        let key = rule_key!(self, "Function");

        // `fn`
        let keyword = self.tokens.get_keyword().ok_or(ParseError::NotMatch)?;
        if !matches!(keyword, MusubuKeyword::Fn) {
            return Err(ParseError::NotMatch);
        }
        self.tokens.next();

        // IDENTIFIER
        let Some(identifier) = self.tokens.get_identifier() else {
            return self.make_memo_from_result(
                key,
                Err(ParseError::Expected {
                    rule: "a function name",
                }),
            );
        };
        let identifier = identifier.to_string();
        self.tokens.next();

        // `(`
        if self.tokens.get_operator() != Some(&MusubuOperator::LeftParenthesis) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`(`" }));
        }
        self.tokens.next();

        // FunctionParameters?
        let params = self
            .option(Self::parse_function_parameters)
            .and_then(|memo| memo.get_node())
            .map(|node| {
                let ASTNode::FunctionParameters(params) = node.as_ref().clone() else {
                    return Err(ParseError::UnexpectedAST);
                };
                Ok(params)
            })
            .transpose()?
            .unwrap_or_default();

        // `)`
        if self.tokens.get_operator() != Some(&MusubuOperator::RightParenthesis) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`)`" }));
        }
        self.tokens.next();

        // FunctionReturnType?
        let return_type = self
            .option(Self::parse_function_return_type)
            .and_then(|memo| memo.get_node())
            .map(|node| {
                let ASTNode::Type(return_type) = node.as_ref().clone() else {
                    return Err(ParseError::UnexpectedAST);
                };
                Ok(return_type)
            })
            .transpose()?;

        // ( BlockExpression | `;` )
        let Ok(body) = self.parse_block_expression() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(ASTNode::Expression(expr)) = body.get_node().as_deref().cloned() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        let span = self.make_span(&key);

        self.make_memo_from_node(
            key,
            Rc::new(
                Item::Function {
                    name: identifier,
                    params,
                    return_type,
                    body: Some(expr),
                }
                .make_item(
                    Visibility::Public, // 仮
                    span,
                ),
            ),
        )
    }

    // FunctionParameters ::= FunctionParam (`,` FunctionParam)* `,`?
    fn parse_function_parameters(&mut self) -> ParseResult {
        let key = rule_key!(self, "FunctionParameters");
        let values = self.comma_separated(Self::parse_function_param, |node| match node {
            ASTNode::FunctionParameter(value) => Some(value.clone()),
            _ => None,
        });
        match values {
            Ok(values) => {
                self.make_memo_from_node(key, Rc::new(ASTNode::FunctionParameters(values)))
            }
            Err(error) => self.make_memo_from_result(key, Err(error)),
        }
    }

    // FunctionParam ::= ( FunctionParamPattern | Type )
    fn parse_function_param(&mut self) -> ParseResult {
        let key = rule_key!(self, "FunctionParam");

        let Ok(result) = self.or([Self::parse_function_param_pattern, Self::parse_type]) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        let span = self.make_span(&key);
        let param = match node.as_ref().clone() {
            ASTNode::Type(param_type) => Spanned {
                node: FunctionParam {
                    pattern: Spanned {
                        node: Pattern::None,
                        span,
                    },
                    param_type,
                },
                span,
            },
            ASTNode::FunctionParameter(param) => param,
            _ => return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST)),
        };

        self.make_memo_from_node(key, Rc::new(ASTNode::FunctionParameter(param)))
    }

    // FunctionParamPattern ::= PatternNoTopAlt `:` ( Type | `...` )
    fn parse_function_param_pattern(&mut self) -> ParseResult {
        let key = rule_key!(self, "FunctionParamPattern");

        // PatternNoTopAlt
        let Ok(result) = self.parse_pattern_no_top_alt() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node().as_deref().cloned() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Pattern(pattern) = node else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        // `:`
        let Some(MusubuOperator::Colon) = self.tokens.get_operator() else {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`:`" }));
        };
        self.tokens.next();

        //TODO
        // (Type | `...`)
        let Ok(result) = self.or([Self::parse_type]) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let Some(node) = result.get_node().as_deref().cloned() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Type(param_type) = node else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        self.make_memo_from(
            key,
            FunctionParam {
                pattern,
                param_type,
            },
        )
    }

    // FunctionReturnType ::= `->` Type
    fn parse_function_return_type(&mut self) -> ParseResult {
        let key = rule_key!(self, "FunctionReturnType");

        // `->`
        let symbol = self.tokens.get_operator().ok_or(ParseError::NotMatch)?;
        if !matches!(symbol, MusubuOperator::RightArrow) {
            return Err(ParseError::NotMatch);
        }
        self.tokens.next();

        // Type
        let return_type = self.parse_type();

        self.make_memo_from_result(key, return_type)
    }
}
