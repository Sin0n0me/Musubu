use super::stream::{TokenStream, tokenize_located};
use super::token::{FloatLiteral, MusubuLiteral, MusubuOperator};
use crate::errors::TokenStreamParseError;
use musubu_ast::AssignOperator;
use musubu_lexer::token::{Symbol, TokenKind};
use musubu_primitive::{BinaryOperator, ComparisonOperator};

fn stream(source: &str, expected: &[TokenKind<'_>]) -> TokenStream {
    let raw = musubu_lexer::tokenize(source).unwrap();
    assert_eq!(raw.len(), expected.len(), "{source}");
    for (token, kind) in raw.iter().zip(expected) {
        assert_eq!(&token.token_kind, kind, "{source}");
    }
    tokenize_located(&raw).unwrap_or_else(|error| panic!("{source}: {error:?}"))
}

fn check_literal(source: &str, raw: &[TokenKind<'_>], expected: MusubuLiteral) {
    let mut tokens = stream(source, raw);
    assert_eq!(tokens.get_literal(), Some(&expected), "{source}");
    assert_eq!(tokens.token_end(0), source.len(), "{source}");
    tokens.next();
    assert!(tokens.get().is_none(), "{source}");
}

#[test]
fn integer_suffixes() {
    use TokenKind::{Identifier, Number};
    for (source, raw, suffix) in [
        ("123", &[Number("123")][..], None),
        ("123i32", &[Number("123"), Identifier("i32")], Some("i32")),
    ] {
        check_literal(
            source,
            raw,
            MusubuLiteral::Integer {
                value: "123".into(),
                suffix: suffix.map(Into::into),
            },
        );
    }
}

#[test]
fn decimal_fraction_and_suffix() {
    use TokenKind::{Identifier, Number};
    let dot = TokenKind::Symbol(Symbol::Dot);
    for (source, raw, value, suffix) in [
        ("1.", &[Number("1"), dot.clone()][..], "1.", None),
        (
            "1.23",
            &[Number("1"), dot.clone(), Number("23")],
            "1.23",
            None,
        ),
        (
            "1.23f32",
            &[Number("1"), dot, Number("23"), Identifier("f32")],
            "1.23",
            Some("f32"),
        ),
    ] {
        check_literal(
            source,
            raw,
            MusubuLiteral::Float(FloatLiteral::Float {
                value: value.into(),
                suffix: suffix.map(Into::into),
            }),
        );
    }
}

#[test]
fn exponent_sign_case_and_suffix() {
    use TokenKind::{Identifier, Number};
    for (source, raw, positive, suffix) in [
        ("1e10", &[Number("1"), Identifier("e10")][..], true, None),
        ("1E10", &[Number("1"), Identifier("E10")], true, None),
        (
            "1e+10",
            &[
                Number("1"),
                Identifier("e"),
                TokenKind::Symbol(Symbol::Plus),
                Number("10"),
            ],
            true,
            None,
        ),
        (
            "1e-10",
            &[
                Number("1"),
                Identifier("e"),
                TokenKind::Symbol(Symbol::Minus),
                Number("10"),
            ],
            false,
            None,
        ),
        (
            "1e10f32",
            &[Number("1"), Identifier("e10f32")],
            true,
            Some("f32"),
        ),
        (
            "1e10f64",
            &[Number("1"), Identifier("e10f64")],
            true,
            Some("f64"),
        ),
    ] {
        check_literal(
            source,
            raw,
            MusubuLiteral::Float(FloatLiteral::Exponent {
                is_plus_exponent: positive,
                significand: "1".into(),
                exponent: "10".into(),
                suffix: suffix.map(Into::into),
            }),
        );
    }
}

#[test]
fn malformed_numbers_report_the_error_at_the_number() {
    use TokenStreamParseError::{InvalidFloatExponent, InvalidNumber, Located};
    for (source, expected) in [
        ("1e", InvalidFloatExponent),
        ("1e.", InvalidFloatExponent),
        ("1e+", InvalidFloatExponent),
        ("1e-.", InvalidNumber),
        ("1..", InvalidNumber),
    ] {
        let raw = musubu_lexer::tokenize(source).unwrap();
        let Located { start, end, error } = tokenize_located(&raw).unwrap_err() else {
            panic!("missing error location for {source}");
        };
        assert_eq!(*error, expected, "{source}");
        assert_eq!(start, 0, "{source}");
        assert!((1..=source.len()).contains(&end), "{source}");
    }
}

#[test]
fn identifiers_join_underscore_segments() {
    use TokenKind::Identifier;
    let underscore = TokenKind::Symbol(Symbol::Underscore);
    for (source, raw) in [
        ("abc", &[Identifier("abc")][..]),
        ("abc123", &[Identifier("abc123")]),
        (
            "a_b_c",
            &[
                Identifier("a"),
                underscore.clone(),
                Identifier("b"),
                underscore,
                Identifier("c"),
            ],
        ),
    ] {
        let mut tokens = stream(source, raw);
        assert_eq!(tokens.get_identifier(), Some(source), "{source}");
        tokens.next();
        assert!(tokens.get().is_none(), "{source}");
    }
}

#[test]
fn operators_use_the_longest_valid_match() {
    use Symbol::{At, Dot, Equal, GreaterThan, Plus};
    use TokenKind::Symbol as Op;
    let mut shift = stream(">>=", &[Op(GreaterThan), Op(GreaterThan), Op(Equal)]);
    assert_eq!(
        shift.get_assign_operator(),
        Some(&AssignOperator::RightShiftAssign)
    );
    shift.next();
    assert!(shift.get().is_none());

    let mut equal = stream("==", &[Op(Equal), Op(Equal)]);
    assert_eq!(
        equal.get_comparison_operator(),
        Some(&ComparisonOperator::Equal)
    );
    equal.next();
    assert!(equal.get().is_none());

    let mut separate = stream(".+", &[Op(Dot), Op(Plus)]);
    assert_eq!(separate.get_operator(), Some(&MusubuOperator::Dot));
    separate.next();
    assert_eq!(
        separate.get_binary_operator(),
        Some(&BinaryOperator::Addition)
    );
    separate.next();
    assert!(separate.get().is_none());

    let mut repeated = stream("@@@", &[Op(At), Op(At), Op(At)]);
    for _ in 0..3 {
        assert_eq!(repeated.get_operator(), Some(&MusubuOperator::At));
        repeated.next();
    }
    assert!(repeated.get().is_none());
}

#[test]
fn leading_dot_is_separate_from_the_integer() {
    let mut tokens = stream(
        ".5",
        &[TokenKind::Symbol(Symbol::Dot), TokenKind::Number("5")],
    );
    assert_eq!(tokens.get_operator(), Some(&MusubuOperator::Dot));
    tokens.next();
    assert_eq!(
        tokens.get_literal(),
        Some(&MusubuLiteral::Integer {
            value: "5".into(),
            suffix: None
        })
    );
    tokens.next();
    assert!(tokens.get().is_none());
}

#[test]
fn whitespace_is_excluded_from_the_literal_span() {
    let raw = musubu_lexer::tokenize("  1  ").unwrap();
    let mut tokens = tokenize_located(&raw).unwrap();
    assert_eq!(tokens.get().unwrap().position, 2);
    assert_eq!(tokens.token_end(0), 3);
    assert_eq!(
        tokens.get_literal(),
        Some(&MusubuLiteral::Integer {
            value: "1".into(),
            suffix: None
        })
    );
    tokens.next();
    assert!(tokens.get().is_none());
}
