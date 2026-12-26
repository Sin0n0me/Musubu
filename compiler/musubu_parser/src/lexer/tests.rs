use super::stream::{TokenStream, tokenize_located};
use super::token::{FloatLiteral, MusubuLiteral, MusubuOperator};
use crate::errors::TokenStreamParseError;
use musubu_ast::AssignOperator;
use musubu_primitive::{BinaryOperator, ComparisonOperator};

fn stream(source: &str) -> TokenStream {
    tokenize_located(source).unwrap_or_else(|error| panic!("{source}: {error:?}"))
}

fn check_literal(source: &str, expected: MusubuLiteral) {
    let mut tokens = stream(source);
    assert_eq!(tokens.get_literal(), Some(&expected), "{source}");
    assert_eq!(tokens.token_end(0), source.len(), "{source}");
    tokens.next();
    assert!(tokens.get().is_none(), "{source}");
}

#[test]
fn integer_suffixes() {
    for (source, suffix) in [("123", None), ("123i32", Some("i32"))] {
        check_literal(
            source,
            MusubuLiteral::Integer {
                value: "123".into(),
                suffix: suffix.map(Into::into),
            },
        );
    }
}

#[test]
fn decimal_fraction_and_suffix() {
    for (source, value, suffix) in [
        ("1.", "1.", None),
        ("1.23", "1.23", None),
        ("1.23f32", "1.23", Some("f32")),
    ] {
        check_literal(
            source,
            MusubuLiteral::Float(FloatLiteral::Float {
                value: value.into(),
                suffix: suffix.map(Into::into),
            }),
        );
    }
}

#[test]
fn exponent_sign_case_and_suffix() {
    for (source, positive, suffix) in [
        ("1e10", true, None),
        ("1E10", true, None),
        ("1e+10", true, None),
        ("1e-10", false, None),
        ("1e10f32", true, Some("f32")),
        ("1e10f64", true, Some("f64")),
    ] {
        check_literal(
            source,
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
        let Located { start, end, error } = tokenize_located(source).unwrap_err() else {
            panic!("missing error location for {source}");
        };
        assert_eq!(*error, expected, "{source}");
        assert_eq!(start, 0, "{source}");
        assert!((1..=source.len()).contains(&end), "{source}");
    }
}

#[test]
fn identifiers_join_underscore_segments() {
    for source in ["abc", "abc123", "a_b_c", "日本語_変数2"] {
        let mut tokens = stream(source);
        assert_eq!(tokens.get_identifier(), Some(source), "{source}");
        tokens.next();
        assert!(tokens.get().is_none(), "{source}");
    }
}

#[test]
fn operators_use_the_longest_valid_match() {
    let mut shift = stream(">>=");
    assert_eq!(
        shift.get_assign_operator(),
        Some(&AssignOperator::RightShiftAssign)
    );
    shift.next();
    assert!(shift.get().is_none());

    let mut equal = stream("==");
    assert_eq!(
        equal.get_comparison_operator(),
        Some(&ComparisonOperator::Equal)
    );
    equal.next();
    assert!(equal.get().is_none());

    let mut separate = stream(".+");
    assert_eq!(separate.get_operator(), Some(&MusubuOperator::Dot));
    separate.next();
    assert_eq!(
        separate.get_binary_operator(),
        Some(&BinaryOperator::Addition)
    );
    separate.next();
    assert!(separate.get().is_none());

    let mut repeated = stream("@@@");
    for _ in 0..3 {
        assert_eq!(repeated.get_operator(), Some(&MusubuOperator::At));
        repeated.next();
    }
    assert!(repeated.get().is_none());
}

#[test]
fn leading_dot_is_separate_from_the_integer() {
    let mut tokens = stream(".5");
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
    let mut tokens = tokenize_located("  1  ").unwrap();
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

#[test]
fn direct_scan_preserves_adjacent_token_boundaries() {
    let source = "  数_2.0.1  1..=2\r\n1.5e-2f64  次 ";
    let mut tokens = stream(source);
    for (index, expected) in [
        "数_2",
        ".",
        "0",
        ".",
        "1",
        "1",
        "..=",
        "2",
        "1.5e-2f64",
        "次",
    ]
    .iter()
    .enumerate()
    {
        let start = tokens.get().unwrap().position;
        assert_eq!(&source[start..tokens.token_end(index)], *expected);
        tokens.next();
    }
    assert!(tokens.get().is_none());
    assert_eq!(tokens.source_end(), source.len());
}

#[test]
fn scanner_errors_retain_utf8_byte_ranges() {
    for (source, end) in [("名前😀", 10), ("名前\u{000c}", 7), ("名前#", 7)] {
        let error = crate::parse(source).unwrap_err();
        assert_eq!(error.range(), Some((6, end)));
    }
}
