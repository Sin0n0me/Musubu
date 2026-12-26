use crate::{
    errors::ParseError,
    lexer::{musubu_keywords::MusubuKeyword, token::MusubuOperator},
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use alloc::{rc::Rc, string::ToString};
use musubu_ast::{ASTNode, Item, StructField, Visibility};
use musubu_span::Spanned;

impl PackratAndPrattParser {
    // Struct ::= StructStruct | TupleStruct
    pub(in crate::parser) fn parse_struct(&mut self) -> ParseResult {
        let key = rule_key!(self, "Struct");

        let result = self.or([Self::parse_struct_struct, Self::parse_tuple_struct]);
        self.make_memo_from_result(key, result)
    }

    // StructStruct ::= `struct` IDENTIFIER GenericParams? WhereClause? ( `{` StructFields? `}` | `;` )
    fn parse_struct_struct(&mut self) -> ParseResult {
        let key = rule_key!(self, "StructStruct");

        // `struct`
        let Some(MusubuKeyword::Struct) = self.tokens.get_keyword() else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        self.tokens.next();

        // IDENTIFIER
        let name = self
            .tokens
            .get_identifier()
            .ok_or(ParseError::NotMatch)?
            .to_string();
        self.tokens.next();

        // `{`
        if self.tokens.get_operator() != Some(&MusubuOperator::LeftBrace) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`{`" }));
        }
        self.tokens.next();

        // StructFields?
        let fields = self
            .option(Self::parse_struct_fields)
            .and_then(|memo| memo.get_node())
            .and_then(|kind| {
                if let ASTNode::StructFields(fields) = kind.as_ref() {
                    Some(fields.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();

        // `}`
        if self.tokens.get_operator() != Some(&MusubuOperator::RightBrace) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`}`" }));
        }
        self.tokens.next();

        let span = self.make_span(&key);
        let item = ASTNode::Item {
            visibility: Visibility::Public,
            item: Spanned {
                node: Item::Struct { name, fields },
                span,
            },
        };

        self.make_memo_from_node(key, Rc::new(item))
    }

    // StructFields ::= StructField (`,` StructField)* `,`?
    pub(in crate::parser) fn parse_struct_fields(&mut self) -> ParseResult {
        let key = rule_key!(self, "StructFields");
        let values = self.comma_separated(Self::parse_struct_field, |node| match node {
            ASTNode::StructField(value) => Some(value.clone()),
            _ => None,
        });
        match values {
            Ok(values) => self.make_memo_from_node(key, Rc::new(ASTNode::StructFields(values))),
            Err(error) => self.make_memo_from_result(key, Err(error)),
        }
    }

    // StructField ::= Visibility? IDENTIFIER `:` Type
    fn parse_struct_field(&mut self) -> ParseResult {
        let key = rule_key!(self, "StructField");

        // visibility
        // TODO
        let visibility = Visibility::Public;

        // IDENTIFIER
        let name = self
            .tokens
            .get_identifier()
            .ok_or(ParseError::NotMatch)?
            .to_string();
        self.tokens.next();

        // `:`
        if self.tokens.get_operator() != Some(&MusubuOperator::Colon) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`:`" }));
        }
        self.tokens.next();

        // Type
        let field_type = self
            .get_node(Self::parse_type)
            .ok()
            .and_then(|kind| {
                if let ASTNode::Type(t) = kind.as_ref() {
                    Some(t.clone())
                } else {
                    None
                }
            })
            .ok_or(ParseError::UnexpectedAST)?;

        self.make_memo_from(
            key,
            StructField {
                visibility,
                name,
                field_type,
            },
        )
    }

    // TupleStruct ::= `struct` IDENTIFIER GenericParams? `(` TupleFields? `)` WhereClause? `;`
    fn parse_tuple_struct(&mut self) -> ParseResult {
        let key = rule_key!(self, "TupleStruct");
        self.make_memo_from_result(key, Err(ParseError::NotMatch))
    }

    // TupleFields ::= TupleField (`,` TupleField)* `,`?

    // TupleField ::= Visibility? Type
}
