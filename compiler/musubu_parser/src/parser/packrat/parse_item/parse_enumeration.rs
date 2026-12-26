use crate::{
    errors::ParseError,
    lexer::{musubu_keywords::MusubuKeyword, token::MusubuOperator},
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use alloc::{rc::Rc, string::ToString, vec::Vec};
use musubu_ast::{ASTNode, EnumItem, Item, Visibility};

impl PackratAndPrattParser {
    // Enumeration ::= `enum` IDENTIFIER GenericParams? WhereClause? `{` EnumItems? `}`
    pub(in crate::parser) fn parse_enumeration(&mut self) -> ParseResult {
        let key = rule_key!(self, "Enumeration");

        // `enum`
        if !matches!(self.tokens.get_keyword(), Some(MusubuKeyword::Enum)) {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        }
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

        let items = self
            .option(Self::parse_enum_items)
            .and_then(|memo| memo.get_node())
            .map(|kind| {
                let ASTNode::EnumItems(items) = kind.as_ref() else {
                    return Err(ParseError::UnexpectedAST);
                };
                Ok(items.clone())
            })
            .transpose()?
            .unwrap_or_default();

        if self.tokens.get_operator() != Some(&MusubuOperator::RightBrace) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`}`" }));
        }
        self.tokens.next();

        let span = self.make_span(&key);
        let item = Item::Enumeration { name, items }.make_item(Visibility::Public, span);
        self.make_memo_from_node(key, Rc::new(item))
    }

    // EnumItems ::= EnumItem ( `,` EnumItem )* `,`?
    fn parse_enum_items(&mut self) -> ParseResult {
        let key = rule_key!(self, "EnumItems");
        let values = self.comma_separated(Self::parse_enum_item, |node| match node {
            ASTNode::EnumItem(value) => Some(value.clone()),
            _ => None,
        });
        match values {
            Ok(values) => self.make_memo_from_node(key, Rc::new(ASTNode::EnumItems(values))),
            Err(error) => self.make_memo_from_result(key, Err(error)),
        }
    }

    // EnumItem ::= Visibility? IDENTIFIER ( EnumItemTuple | EnumItemStruct )? EnumItemDiscriminant?
    fn parse_enum_item(&mut self) -> ParseResult {
        let key = rule_key!(self, "EnumItem");

        let name = self
            .tokens
            .get_identifier()
            .ok_or(ParseError::NotMatch)?
            .to_string();
        self.tokens.next();

        let item = match self.tokens.get_operator() {
            Some(MusubuOperator::LeftParenthesis) => {
                let fields = self.parse_enum_tuple_fields()?;
                EnumItem::TupleItem {
                    visibility: Visibility::Public,
                    name,
                    fields,
                }
            }
            Some(MusubuOperator::LeftBrace) => {
                let node = self.get_node(Self::parse_enum_item_struct)?;
                let ASTNode::StructFields(fields) = node.as_ref() else {
                    return Err(ParseError::UnexpectedAST);
                };
                EnumItem::StructItem {
                    visibility: Visibility::Public,
                    name,
                    fields: fields.clone(),
                }
            }
            _ => EnumItem::UnitItem { name },
        };
        self.make_memo_from(key, item)
    }

    // EnumItemTuple ::= `(` TupleFields? `)`
    fn parse_enum_tuple_fields(
        &mut self,
    ) -> Result<Vec<musubu_span::Spanned<musubu_ast::StructField>>, ParseError> {
        self.tokens.next();
        let mut fields = Vec::new();
        while self.tokens.get_operator() != Some(&MusubuOperator::RightParenthesis) {
            let node = self.get_node(Self::parse_type)?;
            let ASTNode::Type(ty) = node.as_ref() else {
                return Err(ParseError::UnexpectedAST);
            };
            fields.push(musubu_span::Spanned {
                span: ty.span,
                node: musubu_ast::StructField {
                    visibility: Visibility::Public,
                    name: fields.len().to_string(),
                    field_type: ty.clone(),
                },
            });
            if self.tokens.get_operator() != Some(&MusubuOperator::Comma) {
                break;
            }
            self.tokens.next();
        }
        if self.tokens.get_operator() != Some(&MusubuOperator::RightParenthesis) {
            return Err(ParseError::Expected {
                rule: "`,` or `)` after an enum payload type",
            });
        }
        self.tokens.next();
        Ok(fields)
    }

    // EnumItemStruct ::= `{` StructFields? `}`
    fn parse_enum_item_struct(&mut self) -> ParseResult {
        let key = rule_key!(self, "EnumItemStruct");

        if self.tokens.get_operator() != Some(&MusubuOperator::LeftBrace) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`{`" }));
        }
        self.tokens.next();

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

        if self.tokens.get_operator() != Some(&MusubuOperator::RightBrace) {
            return self.make_memo_from_result(key, Err(ParseError::Expected { rule: "`}`" }));
        }
        self.tokens.next();

        self.make_memo_from_node(key, Rc::new(ASTNode::StructFields(fields)))
    }

    // EnumItemDiscriminant ::= `=` Expression
}
