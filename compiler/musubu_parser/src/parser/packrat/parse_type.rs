use crate::{
    errors::ParseError,
    lexer::token::MusubuOperator,
    parser::packrat::{PackratAndPrattParser, ParseResult},
};
use alloc::{boxed::Box, vec::Vec};
use musubu_ast::{ASTNode, Path, PathSegment, TypeKind};
use musubu_span::Spanned;

impl PackratAndPrattParser {
    // Type ::= TypeNoBounds
    pub(in crate::parser) fn parse_type(&mut self) -> ParseResult {
        let key = rule_key!(self, "Type");

        let Ok(kind) = self.get_node(|parser| parser.nested(Self::parse_type_no_bounds)) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Type(_) = kind.as_ref() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        self.make_memo_from_node(key, kind)
    }

    // TypeNoBounds ::= ParenthesizedType
    //                | TypePath
    //                | TupleType
    //                | ReferenceType
    //                | ArrayType
    //                | QualifiedPathInType
    //                | BareFunctionType
    fn parse_type_no_bounds(&mut self) -> ParseResult {
        let key = rule_key!(self, "TypeNoBounds");

        let result = self.or([Self::parse_tuple_type, Self::parse_type_path]);
        self.make_memo_from_result(key, result)
    }

    // TypePath ::= `::`? TypePathSegment (`::` TypePathSegment)*
    fn parse_type_path(&mut self) -> ParseResult {
        let key = rule_key!(self, "TypePath");

        // `::`?
        if let Some(MusubuOperator::Path) = self.tokens.get_operator() {
            self.tokens.next();
        }

        // TypePathSegment
        let Ok(first) = self.get_node(Self::parse_type_path_segment) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };

        // (`::` TypePathSegment)*
        let segments = self.zero_or_more(|parser: &mut Self| -> ParseResult {
            let Some(MusubuOperator::Path) = parser.tokens.get_operator() else {
                return Err(ParseError::NotMatch);
            };
            parser.tokens.next();
            parser.parse_type_path_segment()
        });
        let mut segments = segments
            .into_iter()
            .map(|memo| memo.get_node().ok_or(ParseError::UnexpectedAST))
            .collect::<Result<Vec<_>, _>>()?;
        segments.insert(0, first);

        // 変換
        let segments = segments
            .into_iter()
            .map(|seg| {
                let ASTNode::PathSegment(seg) = seg.as_ref() else {
                    return Err(ParseError::UnexpectedAST);
                };
                Ok(seg.clone())
            })
            .collect::<Result<Vec<_>, _>>()?;

        let span = self.make_span(&key);
        self.make_memo_from(
            key,
            TypeKind::PathType(Spanned {
                node: Box::new(Path { segments }),
                span,
            }),
        )
    }

    // TypePathSegment ::= PathIdentSegment (`::`? GenericArgs)?
    fn parse_type_path_segment(&mut self) -> ParseResult {
        let key = rule_key!(self, "TypePathSegment");

        // PathIdentSegment
        let Ok(segment) = self.get_node(Self::parse_path_ident_segment) else {
            return self.make_memo_from_result(key, Err(ParseError::NotMatch));
        };
        let ASTNode::Segment(name) = segment.as_ref() else {
            return self.make_memo_from_result(key, Err(ParseError::UnexpectedAST));
        };

        let position = self.tokens.get_position();
        if self.tokens.get_operator() == Some(&MusubuOperator::Path) {
            self.tokens.next();
        }
        if self.tokens.get_operator() == Some(&MusubuOperator::LeftParenthesis) {
            self.tokens.next();
            return self.make_memo_from_result(
                key,
                Err(ParseError::Unsupported {
                    feature: "function-style type paths",
                }),
            );
        }
        let arguments = self
            .option(Self::parse_generic_args)
            .and_then(|memo| memo.get_node())
            .map(|node| {
                let ASTNode::Arguments(args) = node.as_ref() else {
                    return Err(ParseError::UnexpectedAST);
                };
                Ok(args.clone())
            })
            .transpose()?;
        if arguments.is_none() {
            // A path separator without generic arguments belongs to the next segment.
            self.tokens.set_position(position);
        }

        self.make_memo_from(
            key,
            PathSegment {
                ident: name.node.clone(),
                arguments: arguments.unwrap_or_default(),
            },
        )
    }
}
