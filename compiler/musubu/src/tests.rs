use alloc::vec;
use musubu_driver::{compile, compile_with_filename};
use musubu_engine::MusubuEngine;
use musubu_primitive::{Integer, Value};
use musubu_vm::errors::VMError;

macro_rules! execution_tests {
    ($($name:ident: $source:literal => $expected:expr;)*) => {
        $(#[test]
        fn $name() {
            assert_result($source, $expected);
        })*
    };
}

fn assert_diagnostic(filename: &str, source: &str, message: &str) {
    let mut engine = MusubuEngine::new();
    assert!(
        !compile_with_filename(&mut engine, filename, source),
        "accepted invalid source: {source}"
    );
    let error = engine.compile_error();
    assert!(error.starts_with("error: "), "{error}");
    assert!(error.contains(message), "expected {message:?}, got {error}");
    assert!(
        error.contains(&alloc::format!("--> {filename}:1:")),
        "{error}"
    );
    assert!(error.contains(source), "{error}");
    assert!(error.contains('^'), "{error}");
}

macro_rules! diagnostic_tests {
    ($($name:ident: $source:literal => $message:literal;)*) => {
        $(#[test]
        fn $name() {
            assert_diagnostic("tests/invalid.msb", $source, $message);
        })*
    };
}

mod definite_assignment;
mod diagnostic_regressions;
mod language_interactions;
mod matrix_arithmetic;

fn execution_error(source: &str) -> VMError {
    let mut engine = MusubuEngine::new();
    assert!(compile(&mut engine, source), "{}", engine.compile_error());
    engine.run_function(0, vec![]).expect_err(source)
}

#[test]
fn integer_division_by_zero() {
    for source in [
        "fn main() -> i32 { 1 / 0 }",
        "fn main() { vec1i32(7) / 0; }",
        "fn main() { mat1x1i32(vec1i32(7)) / 0; }",
    ] {
        let error = execution_error(source);
        assert!(
            matches!(error, VMError::DivisionByZero),
            "{source}: {error:?}"
        );
    }
}

#[test]
fn integer_arithmetic_overflow() {
    for source in [
        "fn main() -> i32 { 2147483647 + 1 }",
        "fn main() -> i32 { -2147483648 - 1 }",
        "fn main() -> i32 { 2147483647 * 2 }",
        "fn main() -> i32 { -2147483648 / -1 }",
        "fn main() -> i32 { let x = -2147483648; -x }",
        "fn main() { let x = -128i8; -x; }",
        "fn main() { vec1i8(127i8) + vec1i8(1i8); }",
        "fn main() { vec1u8(0u8) - vec1u8(1u8); }",
        "fn main() { vec1i32(2147483647) * 2; }",
        "fn main() { vec1i32(-2147483648) / -1; }",
        "fn main() { mat1x1i8(vec1i8(127i8)) + mat1x1i8(vec1i8(1i8)); }",
        "fn main() { mat1x1u8(vec1u8(0u8)) - mat1x1u8(vec1u8(1u8)); }",
        "fn main() { mat1x1i8(vec1i8(100i8)) * mat1x1i8(vec1i8(2i8)); }",
        "fn main() { mat2x1i8(vec1i8(100i8), vec1i8(100i8)) * mat1x2i8(vec2i8(1i8,1i8)); }",
        "fn main() { mat1x1i32(vec1i32(-2147483648)) / -1; }",
    ] {
        let error = execution_error(source);
        assert!(
            matches!(error, VMError::ArithmeticOverflow),
            "{source}: {error:?}"
        );
    }
}

#[test]
fn mat_runtime_bounds_errors() {
    for source in [
        "fn main() { let m = mat1x1i32(vec1i32(1)); let i = 1; m[i]; }",
        "fn main() { let m = mat1x1i32(vec1i32(1)); let i = -1; m[0][i]; }",
        "fn main() { let mut m = mat1x1i32(vec1i32(1)); let i = 1; m[0][i] = 7; }",
        "fn main() { let mut m = mat1x1i32(vec1i32(1)); let i = 1; m[i][0] += 7; }",
        "fn main() { let m = mat1x1i32(vec1i32(1)); let i = 18446744073709551615u64; m[i]; }",
    ] {
        let error = execution_error(source);
        assert!(
            matches!(error, VMError::IndexOutOfBounds),
            "{source}: {error:?}"
        );
    }
}

#[test]
fn mat_legacy_host_values() {
    use musubu_primitive::{Float, Matrix, PrimitiveType, ToPrimitiveType};
    for (ty, value) in [
        (
            "mat3x3",
            Matrix::Matrix3([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].into()),
        ),
        (
            "mat4x4",
            Matrix::Matrix4(
                [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ]
                .into(),
            ),
        ),
    ] {
        let mut engine = MusubuEngine::new();
        let source = alloc::format!("fn main(mut m: {ty}) -> {ty} {{ m[1][0] = 7.0; m * 2.0 }}");
        assert!(compile(&mut engine, &source), "{}", engine.compile_error());
        let Some(Value::Matrix(result)) =
            engine.run_function(0, vec![Value::Matrix(value)]).unwrap()
        else {
            panic!("expected matrix result");
        };
        assert_eq!(result.to_type(), PrimitiveType::from(ty).unwrap());
        let columns = result.columns();
        let Value::Vector(column) = &columns[1] else {
            panic!("expected column vector");
        };
        assert!(
            matches!(column.components().first(), Some(Value::Float(Float::Float32(n))) if *n == 14.0)
        );
    }
}

#[test]
fn vec_legacy_host_values() {
    use musubu_primitive::{Float, PrimitiveType, ToPrimitiveType, Vector};
    for (ty, value) in [
        ("vec3", Vector::Vector3([1.0, 2.0, 3.0].into())),
        ("vec4", Vector::Vector4([1.0, 2.0, 3.0, 4.0].into())),
    ] {
        let mut engine = MusubuEngine::new();
        let source = alloc::format!("fn main(mut v: {ty}) -> {ty} {{ v.x += 1.0; v * 2.0 }}");
        assert!(compile(&mut engine, &source), "{}", engine.compile_error());
        let result = engine.run_function(0, vec![Value::Vector(value)]).unwrap();
        let Some(Value::Vector(result)) = result else {
            panic!("expected vector result");
        };
        assert_eq!(result.to_type(), PrimitiveType::from(ty).unwrap());
        assert!(
            matches!(result.components().first(), Some(Value::Float(Float::Float32(v))) if *v == 4.0)
        );
    }
}

#[test]
fn vec_every_component_is_scaled() {
    use musubu_primitive::{Float, Vector};
    let mut engine = MusubuEngine::new();
    assert!(
        compile(
            &mut engine,
            "fn main() -> vec5 { vec5(1.0, 2.0, 3.0, 4.0, 5.0) * 2.0 }"
        ),
        "{}",
        engine.compile_error()
    );
    let Some(Value::Vector(Vector::Components { elements, .. })) =
        engine.run_function(0, vec![]).unwrap()
    else {
        panic!("expected vector result");
    };
    let values = elements
        .iter()
        .map(|value| {
            let Value::Float(Float::Float32(value)) = value else {
                panic!("expected f32 component");
            };
            *value
        })
        .collect::<alloc::vec::Vec<_>>();
    assert_eq!(values, [2.0, 4.0, 6.0, 8.0, 10.0]);
}

fn assert_result(source: &str, expected: i32) {
    let mut engine = MusubuEngine::new();
    assert!(compile(&mut engine, source), "{}", engine.compile_error());
    let result = engine.run_function(0, vec![]).expect("execution failed");
    assert!(
        matches!(result, Some(Value::Integer(Integer::Int32(value))) if value == expected),
        "expected {expected}, got {result:?}"
    );
}

execution_tests! {
    mat_constructor: "fn main() -> i32 { let m = mat2x3i32(vec3i32(1,2,3), vec3i32(4,5,6)); m[1][0] * 10 + m[0][2] }" => 43;
    mat_default_float: "fn main() -> i32 { let m: mat2x2f32 = mat2x2(vec2(1.0,2.0), vec2(3.0,4.0)); if m[1][0] == 3.0 { 7 } else { 0 } }" => 7;
    mat_dynamic_index: "fn main() -> i32 { let m = mat2x2i32(vec2i32(1,2), vec2i32(3,4)); let c = 1; let r = 0; m[c][r] }" => 3;
    mat_component_update: "fn main() -> i32 { let mut m = mat2x2i32(vec2i32(1,2), vec2i32(3,4)); m[1][0] = 7; m[1][0] }" => 7;
    mat_component_compound: "fn main() -> i32 { let mut m = mat2x2(vec2(1.0,2.0), vec2(3.0,4.0)); m[0][1] += 5.0; m[1][0] *= 2.0; if m[0][1] == 7.0 && m[1][0] == 6.0 { 7 } else { 0 } }" => 7;
    mat_column_update: "fn main() -> i32 { let mut m = mat2x2i32(vec2i32(1,2), vec2i32(3,4)); m[0] = vec2i32(7,8); m[0].x }" => 7;
    mat_column_component_update: "fn main() -> i32 { let mut m = mat2x2i32(vec2i32(1,2), vec2i32(3,4)); m[0].y += 5; m[0][1] }" => 7;
    mat_column_compound: "fn main() -> i32 { let mut m = mat2x2i32(vec2i32(1,2), vec2i32(3,4)); m[0] += vec2i32(2,3); m[0] *= 2; m[0][1] }" => 10;
    mat_nested_place: "fn main() -> i32 { let mut s = S { m: (mat1x2i32(vec2i32(1,2)),) }; s.m.0[0][1] += 5; s.m.0[0][1] } struct S { m: (mat1x2i32,) }" => 7;
    mat_index_once: "fn main() -> i32 { let mut n = 0; let mut m = mat1x2i32(vec2i32(1,2)); m[({ n += 1; 0 })][({ n += 1; 1 })] += ({ n += 1; 5 }); n * 100 + m[0][1] }" => 307;
    mat_compound_snapshot: "fn main() -> i32 { let mut m = mat1x2i32(vec2i32(1,2)); m[0][0] += ({ m[0][0] = 9; 3 }); m[0][0] }" => 4;
    mat_index_widths: "fn main() -> i32 { let m = mat1x2i32(vec2i32(1,7)); let c = 0u64; let r = 1i8; m[c][r] }" => 7;
    mat_add_sub: "fn main() -> i32 { let a = mat1x2i32(vec2i32(1,2)); let b = mat1x2i32(vec2i32(3,4)); let c = a + b - a; c[0][0] + c[0][1] }" => 7;
    mat_scalar_right: "fn main() -> i32 { let m = mat1x2i32(vec2i32(3,4)) * 2; m[0][0] + m[0][1] }" => 14;
    mat_scalar_left: "fn main() -> i32 { let m = 2 * mat1x2i32(vec2i32(3,4)); m[0][0] + m[0][1] }" => 14;
    mat_scalar_divide: "fn main() -> i32 { let m = mat1x2i32(vec2i32(-7,9)) / 2; m[0][0] * 10 + m[0][1] }" => -26;
    mat_compound_matrix: "fn main() -> i32 { let mut m = mat2x2i32(vec2i32(1,2), vec2i32(3,4)); let b = mat2x2i32(vec2i32(2,0), vec2i32(0,3)); m *= b; m[0][1] + m[1][0] }" => 13;
    mat_compound_scalar: "fn main() -> i32 { let mut m = mat1x2i32(vec2i32(1,2)); let b = mat1x2i32(vec2i32(3,4)); m += b; m -= b; m *= 4; m /= 2; m[0][1] }" => 4;
    mat_float64_product: "fn main() -> i32 { let m = mat1x2f64(vec2f64(1.5f64,2.0f64)); let v = m * vec1f64(2.0f64); if v.x == 3.0f64 && v.y == 4.0f64 { 7 } else { 0 } }" => 7;
    mat_unsigned_product: "fn main() -> i32 { let m = mat1x1u8(vec1u8(3u8)); let n = m * m; if n[0][0] == 9u8 { 7 } else { 0 } }" => 7;
    mat_function: "fn main() -> i32 { read(make()) } fn make() -> mat1x2i32 { mat1x2i32(vec2i32(3,4)) } fn read(m: mat1x2i32) -> i32 { m[0][0] + m[0][1] }" => 7;
    mat_explicit_return: "fn main() -> i32 { make()[0][0] } fn make() -> mat1x1i32 { return mat1x1i32(vec1i32(7)); }" => 7;
    mat_product_return_type: "fn main() -> i32 { make()[0][2] } fn make() -> mat1x3i32 { mat2x3i32(vec3i32(1,2,3), vec3i32(4,5,6)) * mat1x2i32(vec2i32(2,3)) }" => 24;
    mat_vector_return_type: "fn main() -> i32 { make().z } fn make() -> vec3i32 { mat2x3i32(vec3i32(1,2,3), vec3i32(4,5,6)) * vec2i32(2,3) }" => 24;
    mat_copy: "fn main() -> i32 { let m = mat1x1i32(vec1i32(3)); let mut n = m; n[0][0] = 7; m[0][0] * 10 + n[0][0] }" => 37;
    mat_column_copy: "fn main() -> i32 { let m = mat1x1i32(vec1i32(3)); let mut c = m[0]; c.x = 7; m[0][0] * 10 + c.x }" => 37;
    mat_constructor_order: "fn main() -> i32 { let mut n = 0; let m = mat2x1i32(({ n += 1; vec1i32(n) }), ({ n += 1; vec1i32(n) })); m[0][0] * 10 + m[1][0] }" => 12;
    mat_array_loop: "fn main() -> i32 { let mut n = 0; for m in [mat1x1i32(vec1i32(3)), mat1x1i32(vec1i32(4))] { n += m[0][0]; } n }" => 7;
    mat_enum: "fn main() -> i32 { match E::M(mat1x1i32(vec1i32(7))) { E::M(m) => m[0][0] } } enum E { M(mat1x1i32) }" => 7;
    mat_index_local_registers: "fn main() -> i32 { let mut m = mat1x2i32(vec2i32(1,2)); m[({ let i = 0; i })][({ let j = 1; j })] += 5; m[0][1] }" => 7;
    mat_left_vector_compound: "fn main() -> i32 { let mut v = vec2i32(2,3); v *= mat2x2i32(vec2i32(1,2),vec2i32(3,4)); v.x + v.y }" => 26;
    mat_operand_snapshot: "fn main() -> i32 { let mut m = mat1x1i32(vec1i32(3)); let n = m + ({ m[0][0] = 7; m }); n[0][0] }" => 10;
    mat_loop_value: "fn main() -> i32 { let m = loop { break mat1x1i32(vec1i32(7)); }; m[0][0] }" => 7;
    mat_immutable_nested: "fn main() -> i32 { let m = mat1x1i32(vec1i32(7)); let (n,) = (m,); n[0][0] }" => 7;
    vec_default_constructor: "fn main() -> i32 { let v = vec3(1.0, 2.0, 3.0); if v.x == 1.0 && v.y == 2.0 && v.z == 3.0 { 7 } else { 0 } }" => 7;
    vec_four_components: "fn main() -> i32 { let v: vec4f32 = vec4(1.0, 2.0, 3.0, 4.0); if v.w == 4.0 { 7 } else { 0 } }" => 7;
    vec_integer_constructor: "fn main() -> i32 { let v = vec2i16(3i16, 4i16); if v.x + v.y == 7i16 { 7 } else { 0 } }" => 7;
    vec_float64: "fn main() -> i32 { let v = vec2f64(1.5f64, 2.0f64) * 2.0f64; if v.x == 3.0f64 && v.y == 4.0f64 { 7 } else { 0 } }" => 7;
    vec_add_subtract: "fn main() -> i32 { let v = vec2i32(1, 2) + vec2i32(3, 5) - vec2i32(1, 3); v.x + v.y }" => 7;
    vec_float_add_subtract: "fn main() -> i32 { let v = vec3(1.0, 2.0, 3.0) + vec3(2.0, 4.0, 6.0) - vec3(1.0, 2.0, 3.0); if v.z == 6.0 { 7 } else { 0 } }" => 7;
    vec_scalar_multiply: "fn main() -> i32 { let v = vec2i32(3, 4) * 2; v.x + v.y }" => 14;
    vec_scalar_left: "fn main() -> i32 { let v = 2 * vec2i32(3, 4); v.x + v.y }" => 14;
    vec_scalar_divide: "fn main() -> i32 { let v = vec2i32(-7, 9) / 2; v.x * 10 + v.y }" => -26;
    vec_float_divide: "fn main() -> i32 { let v = vec2(3.0, 5.0) / 2.0; if v.x == 1.5 && v.y == 2.5 { 7 } else { 0 } }" => 7;
    vec_component_update: "fn main() -> i32 { let mut v = vec4(1.0, 2.0, 3.0, 4.0); v.x = 7.0; v.y += 3.0; v.z *= 2.0; v.w /= 2.0; if v.x == 7.0 && v.y == 5.0 && v.z == 6.0 && v.w == 2.0 { 7 } else { 0 } }" => 7;
    vec_compound_assignment: "fn main() -> i32 { let mut v = vec2i32(1, 2); v += vec2i32(3, 4); v -= vec2i32(1, 2); v *= 4; v /= 2; v.x + v.y }" => 14;
    vec_copy: "fn main() -> i32 { let v = vec2i32(3, 4); let mut w = v; w.x = 7; v.x * 10 + w.x }" => 37;
    vec_struct_tuple_update: "fn main() -> i32 { let mut s = S { v: (vec2i32(1, 2),) }; s.v.0.y = 7; s.v.0 += vec2i32(1, 1); s.v.0.y } struct S { v: (vec2i32,) }" => 8;
    vec_function: "fn main() -> i32 { read(make()) } fn make() -> vec2i32 { vec2i32(3, 4) } fn read(v: vec2i32) -> i32 { v.x + v.y }" => 7;
    vec_left_multiply_return: "fn main() -> i32 { make().y } fn make() -> vec2i32 { 2 * vec2i32(3, 4) }" => 8;
    vec_explicit_return: "fn main() -> i32 { make().x } fn make() -> vec2i32 { return vec2i32(7, 4); }" => 7;
    vec_loop_result: "fn main() -> i32 { let v = loop { break 2 * vec2i32(3, 4); }; v.y }" => 8;
    vec_match_payload: "fn main() -> i32 { match E::V(vec2i32(3, 4)) { E::V(mut v) => { v.x += v.y; v.x } } } enum E { V(vec2i32) }" => 7;
    vec_array: "fn main() -> i32 { let mut s = vec2i32(0, 0); for v in [vec2i32(1, 2), vec2i32(2, 2)] { s += v; } s.x + s.y }" => 7;
    vec_constructor_order: "fn main() -> i32 { let mut n = 0; let v = vec2i32({ n += 1; n }, { n += 1; n }); v.x * 10 + v.y }" => 12;
    vec_operand_snapshot: "fn main() -> i32 { let mut v = vec2i32(1, 2); let w = v + ({ v.x = 7; v }); w.x * 10 + w.y }" => 84;
    vec_scalar_once: "fn main() -> i32 { let mut n = 1; let v = vec3i32(1, 2, 3) * ({ n += 1; n }); n * 100 + v.x * 10 + v.z }" => 226;
    vec_left_scalar_once: "fn main() -> i32 { let mut n = 1; let v = ({ n += 1; n }) * vec3i32(1, 2, 3); n * 100 + v.x * 10 + v.z }" => 226;
    vec_dimension_one: "fn main() -> i32 { vec1i32(7).x }" => 7;
    vec_dimension_five: "fn main() -> i32 { let v = vec5i32(1, 2, 3, 4, 5) * 2; v.w }" => 8;
    vec_unsigned: "fn main() -> i32 { let v = vec2u8(3u8, 4u8) * 2u8; if v.x + v.y == 14u8 { 7 } else { 0 } }" => 7;
    vec_default_type_alias: "fn main() -> i32 { let v: vec2 = vec2f32(3.0, 4.0); if v.x + v.y == 7.0 { 7 } else { 0 } }" => 7;
    vec_float_component_expression: "fn main() -> i32 { let v = vec2(1.0 + 2.0, 4.0 / 2.0); if v.x + v.y == 5.0 { 7 } else { 0 } }" => 7;
    tuple_fields: "fn main() -> i32 { let t = (7, true); if t.1 { t.0 } else { 0 } }" => 7;
    tuple_single: "fn main() -> i32 { let t: (i32,) = (7,); t.0 }" => 7;
    tuple_grouped: "fn main() -> i32 { let t: (i32) = (7); t }" => 7;
    tuple_nested_fields: "fn main() -> i32 { let t = ((1, 7), false); t.0.1 }" => 7;
    tuple_mutation: "fn main() -> i32 { let mut t = ((1, 2), true); t.0.1 += 5; t.0.1 }" => 7;
    tuple_reassignment: "fn main() -> i32 { let mut t = (1, true); t = (7, false); t.0 }" => 7;
    tuple_function: "fn main() -> i32 { read(make(7)) } fn make(n: i32) -> (i32, bool) { (n, true) } fn read(t: (i32, bool)) -> i32 { t.0 }" => 7;
    tuple_return: "fn main() -> i32 { make().0 } fn make() -> (i32,) { return (7,); }" => 7;
    tuple_unit: "fn main() -> i32 { let u: () = (); let () = u; match u { () => 7 } }" => 7;
    tuple_unit_call: "fn main() -> i32 { let t = (nothing(), 7); consume(t.0); t.1 } fn nothing() -> () {} fn consume(u: ()) { let () = u; }" => 7;
    tuple_unit_block: "fn main() -> i32 { let t = ({}, 7); let ((), n) = t; n }" => 7;
    tuple_let: "fn main() -> i32 { let (a, b): (i32, i32) = (3, 4); a + b }" => 7;
    tuple_let_nested: "fn main() -> i32 { let ((_, mut x), (y,)) = ((0, 3), (4,)); x += y; x }" => 7;
    tuple_let_once: "fn main() -> i32 { let mut n = 0; let (a, b) = { n += 1; (n, n) }; n * 100 + a * 10 + b }" => 111;
    tuple_order: "fn main() -> i32 { let mut n = 0; let (a, b) = ({ n += 1; n }, { n += 1; n }); a * 10 + b }" => 12;
    tuple_snapshot: "fn main() -> i32 { let mut n = 1; let t = (n, { n = 7; n }); t.0 * 10 + t.1 }" => 17;
    tuple_let_shadow: "fn main() -> i32 { let a = 3; { let (a, b) = (4, a); a + b } }" => 7;
    tuple_unit_break: "fn main() -> i32 { let () = loop { break (); }; 7 }" => 7;
    tuple_unit_return: "fn main() -> i32 { let () = nothing(); 7 } fn nothing() -> () { return (); }" => 7;
    tuple_match_unit_result: "fn main() -> i32 { let (u, n) = (match (1,) { (_) => {} }, 7); let () = u; n }" => 7;
    tuple_copy: "fn main() -> i32 { let t = (3,); let mut u = t; u.0 = 7; t.0 * 10 + u.0 }" => 37;
    tuple_struct: "fn main() -> i32 { let mut s = S { t: (S2 { n: 3 },) }; s.t.0.n += 4; s.t.0.n } struct S { t: (S2,) } struct S2 { n: i32 }" => 7;
    tuple_enum_payload: "fn main() -> i32 { match E::V((3, 4)) { E::V((a, b)) => a + b } } enum E { V((i32, i32)) }" => 7;
    tuple_array: "fn main() -> i32 { let mut s = 0; for t in [(1, 2), (3, 1)] { let (a, b) = t; s += a + b; } s }" => 7;
    tuple_match: "fn main() -> i32 { match (3, (4,)) { (a, (b,)) => a + b } }" => 7;
    tuple_match_binding: "fn main() -> i32 { match (7,) { t => t.0 } }" => 7;
    tuple_match_mut: "fn main() -> i32 { let t = (3,); let n = match t { (mut a,) => { a += 4; a } }; t.0 * 10 + n }" => 37;
    tuple_match_enum_product: "fn main() -> i32 { match (E::B, E::B) { (E::A, _) => 1, (E::B, E::A) => 2, (E::B, E::B) => 7 } } enum E { A, B }" => 7;
    tuple_match_once: "fn main() -> i32 { let mut n = 0; let r = match { n += 1; (n,) } { (a,) => a }; n * 10 + r }" => 11;
    tuple_match_return: "fn main() -> i32 { match (7,) { (a,) => return a } }" => 7;
    tuple_match_break: "fn main() -> i32 { loop { match (7,) { (a,) => break a } } }" => 7;
    tuple_match_result: "fn main() -> i32 { let t = match E::B { E::A => (1,), E::B => (7,) }; t.0 } enum E { A, B }" => 7;
    tuple_uninhabited: "fn main() -> i32 { 7 } fn impossible(t: (Empty,)) -> (i32,) { match t {} } enum Empty {}" => 7;
    tuple_type_namespace: "fn main() -> i32 { let S = 2; let t: (S,) = (S { x: 7 },); t.0.x } struct S { x: i32 }" => 7;
    tuple_grouped_pattern: "fn main() -> i32 { let (a) = 7; match (a,) { ((b),) => b } }" => 7;
    enum_subject_once: "fn main() -> i32 { let mut n = 0; let r = match { n += 1; E::V(n) } { E::A => 0, E::V(x) => x }; n * 10 + r } enum E { A, V(i32) }" => 11;
    enum_named_evaluation_order: "fn main() -> i32 { let mut n = 0; let v = E::V { y: { n += 1; n }, x: { n += 1; n } }; match v { E::V { x, y } => x * 10 + y } } enum E { V { x: i32, y: i32 } }" => 21;
    enum_match_shadow: "fn main() -> i32 { let x = 3; let n = match E::V(7) { E::V(x) => x }; x * 10 + n } enum E { V(i32) }" => 37;
    enum_match_mut_named: "fn main() -> i32 { match (E::V { x: 3 }) { E::V { mut x } => { x += 4; x } } } enum E { V { x: i32 } }" => 7;
    enum_payload_wildcard: "fn main() -> i32 { match E::V(1, 7) { E::V(_, n) => n } } enum E { V(i32, i32) }" => 7;
    enum_nested_coverage_product: "fn main() -> i32 { match E::Pair(I::B, I::B) { E::Pair(I::A, _) => 1, E::Pair(I::B, I::A) => 2, E::Pair(I::B, I::B) => 7 } } enum E { Pair(I, I) } enum I { A, B }" => 7;
    enum_match_in_condition: "fn main() -> i32 { if match E::A { E::A => { let e = E::V { x: 1 }; true }, E::V { .. } => false } { 7 } else { 0 } } enum E { A, V { x: i32 } }" => 7;
    enum_match_break_value: "fn main() -> i32 { loop { match E::V(7) { E::A => break 0, E::V(n) => break n } } } enum E { A, V(i32) }" => 7;
    enum_return_from_match: "fn main() -> i32 { match make(E::A) { E::A => 0, E::V(n) => n } } fn make(e: E) -> E { match e { E::A => return E::V(7), E::V(n) => return E::V(n) } } enum E { A, V(i32) }" => 7;
    enum_empty_type_match: "fn main() -> i32 { 7 } fn impossible(e: Empty) -> E { match e {} } enum Empty {} enum E { A }" => 7;
    enum_trailing_commas: "fn main() -> i32 { match E::V(7,) { E::V(n,) => { n }, } } enum E { V(i32,), }" => 7;
    enum_unit: "fn main() -> i32 { let c = Color::Blue; match c { Color::Red => 1, Color::Blue => 2 } } enum Color { Red, Blue }" => 2;
    enum_tuple: "fn main() -> i32 { let v = Number::Value(7); match v { Number::None => 0, Number::Value(x) => x } } enum Number { None, Value(i32) }" => 7;
    enum_named: "fn main() -> i32 { let v = Number::Pair { y: 4, x: 3 }; match v { Number::Pair { x, y } => x * 10 + y } } enum Number { Pair { x: i32, y: i32 } }" => 34;
    enum_function: "fn main() -> i32 { read(make(7)) } fn make(x: i32) -> Number { Number::Value(x) } fn read(n: Number) -> i32 { match n { Number::None => 0, Number::Value(x) => x } } enum Number { None, Value(i32) }" => 7;
    enum_explicit_return: "fn main() -> i32 { match make() { E::V(x) => x } } fn make() -> E { return E::V(7); } enum E { V(i32) }" => 7;
    enum_match_wildcard: "fn main() -> i32 { match E::B { E::A => 1, _ => 7 } } enum E { A, B, C }" => 7;
    enum_match_binding: "fn main() -> i32 { match E::B { v => match v { E::A => 0, E::B => 7 } } } enum E { A, B }" => 7;
    enum_named_rest: "fn main() -> i32 { match (E::V { x: 7, y: 2 }) { E::V { x: n, .. } => n } } enum E { V { x: i32, y: i32 } }" => 7;
    enum_nested_pattern: "fn main() -> i32 { match Outer::V(Inner::B(7)) { Outer::V(Inner::A) => 0, Outer::V(Inner::B(x)) => x } } enum Outer { V(Inner) } enum Inner { A, B(i32) }" => 7;
    enum_copy_payload: "fn main() -> i32 { let e = E::V(Point { x: 3 }); let n = match e { E::V(mut p) => { p.x = 8; p.x } }; match e { E::V(p) => p.x * 10 + n } } enum E { V(Point) } struct Point { x: i32 }" => 38;
    enum_in_struct: "fn main() -> i32 { let mut p = Point { e: E::A }; p.e = E::B(7); match p.e { E::A => 0, E::B(n) => n } } struct Point { e: E } enum E { A, B(i32) }" => 7;
    enum_array: "fn main() -> i32 { let mut s = 0; for e in [E::A, E::B(7)] { s += match e { E::A => 1, E::B(n) => n }; } s } enum E { A, B(i32) }" => 8;
    enum_match_returns: "fn main() -> i32 { match E::B(7) { E::A => return 0, E::B(n) => return n, } } enum E { A, B(i32) }" => 7;
    enum_match_mixed_return: "fn main() -> i32 { match E::B(7) { E::A => return 0, E::B(n) => n } } enum E { A, B(i32) }" => 7;
    enum_match_continue: "fn main() -> i32 { let mut s = 0; for e in [E::A, E::B(7)] { let x = match e { E::A => continue, E::B(n) => n }; s += x; } s } enum E { A, B(i32) }" => 7;
    enum_reassignment: "fn main() -> i32 { let mut e: E = E::A; e = E::B(7); match e { E::A => 0, E::B(n) => n } } enum E { A, B(i32) }" => 7;
    enum_empty_shapes: "fn main() -> i32 { let a = E::T(); let b = E::S {}; match a { E::U => 0, E::T() => match b { E::U => 0, E::T() => 1, E::S {} => 7 }, E::S {} => 2 } } enum E { U, T(), S {} }" => 7;
    enum_multi_payload: "fn main() -> i32 { match E::V(3, 4) { E::V(x, y) => x * 10 + y } } enum E { V(i32, i32) }" => 34;
    struct_type_namespace: "fn main() -> i32 { let Point = 9; let p: Point = Point { x: Point }; p.x } struct Point { x: i32 }" => 9;
    struct_operand_snapshot: "fn main() -> i32 { let mut p = Point { x: 3 }; let q = Pair { x: p.x, y: { p.x = 7; p.x } }; q.x + q.y } struct Point { x: i32 } struct Pair { x: i32, y: i32 }" => 10;
    struct_infinite_function: "fn main() -> i32 { 7 } fn forever() -> Point { loop {} } struct Point { x: i32 }" => 7;
    struct_return_from_loop: "fn main() -> i32 { make().x } fn make() -> Point { loop { return Point { x: 7 }; } } struct Point { x: i32 }" => 7;
    struct_bool_field: "fn main() -> i32 { let mut p = Flag { active: false }; p.active = true; if p.active { 7 } else { 0 } } struct Flag { active: bool }" => 7;
    struct_return_branches: "fn main() -> i32 { make(true).x } fn make(b: bool) -> Point { if b { return Point { x: 7 }; } else { return Point { x: 0 }; } } struct Point { x: i32 }" => 7;
    struct_initializer_evaluation_order: "fn main() -> i32 { let mut i = 0; let p = Point { y: { i += 1; i }, x: { i += 1; i } }; p.x * 10 + p.y } struct Point { x: i32, y: i32 }" => 21;
    struct_nested_copy: "fn main() -> i32 { let p = Outer { p: Point { x: 3 } }; let mut q = p; q.p.x = 8; p.p.x * 10 + q.p.x } struct Outer { p: Point } struct Point { x: i32 }" => 38;
    struct_mutable_parameter: "fn main() -> i32 { let p = Point { x: 3 }; let q = change(p); p.x * 10 + q.x } fn change(mut p: Point) -> Point { p.x = 8; p } struct Point { x: i32 }" => 38;
    struct_replace_nested: "fn main() -> i32 { let mut o = Outer { p: Point { x: 1 } }; o.p = Point { x: 7 }; o.p.x } struct Outer { p: Point } struct Point { x: i32 }" => 7;
    struct_literal_in_for_array: "fn main() -> i32 { let mut s = 0; for p in [Point { x: 2 }, Point { x: 3 }] { s += p.x; } s } struct Point { x: i32 }" => 5;
    struct_literal_in_condition_call: "fn main() -> i32 { if positive(Point { x: 1 }) { 7 } else { 0 } } fn positive(p: Point) -> bool { p.x > 0 } struct Point { x: i32 }" => 7;
    struct_literal_in_parentheses: "fn main() -> i32 { if (Point { x: 1 }).x == 1 { 7 } else { 0 } } struct Point { x: i32 }" => 7;
    struct_loop_value: "fn main() -> i32 { let p = loop { break Point { x: 7 }; }; p.x } struct Point { x: i32 }" => 7;
    struct_repeat_copy: "fn main() -> i32 { let mut s = 0; for mut p in [Point { x: 2 }; 3] { p.x += 1; s += p.x; } s } struct Point { x: i32 }" => 9;
    struct_literal: "fn main() -> i32 { let p = Point { x: 3, y: 4 }; p.x + p.y } struct Point { x: i32, y: i32 }" => 7;
    struct_field_order: "fn main() -> i32 { let p = Point { y: 4, x: 3 }; p.x * 10 + p.y } struct Point { x: i32, y: i32 }" => 34;
    struct_mutation: "fn main() -> i32 { let mut p = Point { x: 3 }; p.x = 7; p.x += 2; p.x } struct Point { x: i32 }" => 9;
    struct_nested: "fn main() -> i32 { let mut o = Outer { p: Point { x: 3 } }; o.p.x += 4; o.p.x } struct Outer { p: Point } struct Point { x: i32 }" => 7;
    struct_copy: "fn main() -> i32 { let p = Point { x: 3 }; let mut q = p; q.x = 8; p.x * 10 + q.x } struct Point { x: i32 }" => 38;
    struct_functions: "fn main() -> i32 { let p: Point = make(7); sum(p) } fn make(x: i32) -> Point { Point { x } } fn sum(p: Point) -> i32 { p.x } struct Point { x: i32 }" => 7;
    struct_explicit_return: "fn main() -> i32 { make().x } fn make() -> Point { return Point { x: 9 }; } struct Point { x: i32 }" => 9;
    struct_empty: "fn main() -> i32 { let e = Empty {}; consume(e); 7 } fn consume(e: Empty) {} struct Empty {}" => 7;
    struct_loop_condition: "fn main() -> i32 { let mut p = Point { x: 0 }; while p.x < 3 { p.x += 1; } if p.x == 3 { 7 } else { 0 } } struct Point { x: i32 }" => 7;
    struct_array: "fn main() -> i32 { let a = [Point { x: 2 }, Point { x: 3 }]; let mut s = 0; for p in a { s += p.x; } s } struct Point { x: i32 }" => 5;
    false_while_skips_body: "fn main() -> i32 { let mut x = 7; while false { x = 0; } x }" => 7;
    while_break: "fn main() -> i32 { let mut i = 0; while i < 10 { i += 1; if i == 3 { break; } } i }" => 3;
    nested_continue: "fn main() -> i32 { let mut s = 0; for i in 0..3 { for j in 0..3 { if j == 1 { continue; } s += 1; } } s }" => 6;
    sequential_loops: "fn main() -> i32 { let mut s = 0; for i in 0..3 { s += i; } for i in [4, 5] { s += i; } s }" => 12;
    return_from_for: "fn main() -> i32 { for i in [4, 5] { return i; } 0 }" => 4;
    boolean_array: "fn main() -> i32 { let mut s = 0; for b in [true, false, true] { if b { s += 1; } } s }" => 2;
    float_array: "fn main() -> i32 { let mut s = 0; for f in [1.0, 2.0, 3.0] { if f > 1.0 { s += 1; } } s }" => 2;
    singleton_inclusive_range: "fn main() -> i32 { let mut s = 0; for i in 7..=7 { s += i; } s }" => 7;
    reversed_inclusive_range: "fn main() -> i32 { let mut s = 0; for i in 5..=2 { s += 1; } s }" => 0;
    nested_loop_values: "fn main() -> i32 { loop { let x = loop { break 6; }; break x + 1; } }" => 7;
    if_else_value_in_loop: "fn main() -> i32 { let mut s = 0; for i in 0..3 { let x = if i == 1 { 10 } else { 2 }; s += x; } s }" => 14;
    unit_break_value: "fn main() -> i32 { let mut x = 0; loop { break { x = 7; }; } x }" => 7;
    while_condition: "fn main() -> i32 { let mut i = 0; let mut s = 0; while i < 5 { s += i; i += 1; } s }" => 10;
    exclusive_range: "fn main() -> i32 { let mut s = 0; for i in 0..5 { s += i; } s }" => 10;
    inclusive_range: "fn main() -> i32 { let mut s = 0; for i in 0..=5 { s += i; } s }" => 15;
    array_iteration: "fn main() -> i32 { let mut s = 0; for i in [1, 2, 3,] { s += i; } s }" => 6;
    repeated_array: "fn main() -> i32 { let mut s = 0; for i in [3; 4] { s += i; } s }" => 12;
    empty_array: "fn main() -> i32 { let mut s = 0; for i in [] { s += 1; } s }" => 0;
    zero_repeat: "fn main() -> i32 { let mut s = 0; for i in [1; 0] { s += 1; } s }" => 0;
    nested_arrays: "fn main() -> i32 { let mut s = 0; for a in [[1, 2], [3, 4]] { for i in a { s += i; } } s }" => 10;
    for_continue: "fn main() -> i32 { let mut s = 0; for i in 0..6 { if i == 2 { continue; } s += i; } s }" => 13;
    for_break: "fn main() -> i32 { let mut s = 0; for i in 0..6 { if i == 3 { break; } s += i; } s }" => 3;
    nested_break: "fn main() -> i32 { let mut s = 0; for i in 0..3 { for j in 0..5 { if j == 2 { break; } s += 1; } } s }" => 6;
    loop_value: "fn main() -> i32 { let x = loop { break 42; }; x }" => 42;
    loop_continue: "fn main() -> i32 { let mut i = 0; loop { i += 1; if i < 3 { continue; } break i; } }" => 3;
    while_continue: "fn main() -> i32 { let mut i = 0; let mut s = 0; while i < 5 { i += 1; if i == 2 { continue; } s += i; } s }" => 13;
    return_from_loop: "fn main() -> i32 { loop { return 42; } }" => 42;
    bounds_evaluated_once: "fn main() -> i32 { let mut end = 5; let mut s = 0; for i in 0..end { end = 0; s += i; } s }" => 10;
    array_evaluated_once: "fn main() -> i32 { let mut a = [1, 2]; let mut s = 0; for i in a { a = [9, 9]; s += i; } s }" => 3;
    mutable_binding: "fn main() -> i32 { let mut s = 0; for mut i in 0..3 { i = 100; s += i; } s }" => 300;
    shadowed_binding: "fn main() -> i32 { let i = 99; let mut s = 0; for i in 0..3 { s += i; } s + i }" => 102;
    wildcard_binding: "fn main() -> i32 { let mut s = 0; for _ in [1, 2, 3] { s += 1; } s }" => 3;
    negative_range: "fn main() -> i32 { let mut s = 0; for i in -3..=3 { s += i; } s }" => 0;
    signed_minimum: "fn main() -> i32 { let mut s = 0; for i in -128i8..=-127i8 { s += 1; } s }" => 2;
    inclusive_maximum: "fn main() -> i32 { let mut s = 0; for i in 254u8..=255u8 { s += 1; } s }" => 2;
    inclusive_u64_maximum: "fn main() -> i32 { let mut s = 0; for i in 18446744073709551615u64..=18446744073709551615u64 { s += 1; } s }" => 1;
    empty_range: "fn main() -> i32 { let mut s = 0; for i in 255u8..255u8 { s += 1; } s }" => 0;
    reversed_range: "fn main() -> i32 { let mut s = 0; for i in 5..2 { s += 1; } s }" => 0;
    stored_range: "fn main() -> i32 { let r = 0..3; let mut s = 0; for i in r { s += i; } s }" => 3;
    function_parameter: "fn main() -> i32 { sum(5) } fn sum(n: i32) -> i32 { let mut s = 0; for i in 0..n { s += i; } s }" => 10;
}

diagnostic_tests! {
    mat_wrong_column_count: "fn main() { mat2x3(vec3(1.0,2.0,3.0)); }" => "expects 2 columns, found 1";
    mat_wrong_row_count: "fn main() { mat1x3(vec2(1.0,2.0)); }" => "type mismatch";
    mat_wrong_component_type: "fn main() { mat1x2(vec2i32(1,2)); }" => "type mismatch";
    mat_scalar_constructor: "fn main() { mat1x1(1.0); }" => "type mismatch";
    mat_invalid_index_type: "fn main() { let m = mat1x1i32(vec1i32(1)); m[true]; }" => "index must be an integer";
    mat_column_out_of_bounds: "fn main() { mat1x2i32(vec2i32(1,2))[1]; }" => "out of bounds for length 1";
    mat_row_out_of_bounds: "fn main() { mat1x2i32(vec2i32(1,2))[0][2]; }" => "out of bounds for length 2";
    mat_negative_index: "fn main() { mat1x1i32(vec1i32(1))[-1]; }" => "out of bounds";
    mat_immutable_element: "fn main() { let m = mat1x1i32(vec1i32(1)); m[0][0] = 2; }" => "immutable";
    mat_wrong_update_type: "fn main() { let mut m = mat1x1i32(vec1i32(1)); m[0][0] = 2.0; }" => "type mismatch";
    mat_wrong_column_update: "fn main() { let mut m = mat1x2i32(vec2i32(1,2)); m[0] = vec1i32(3); }" => "type mismatch";
    mat_wrong_product_dimensions: "fn main() { mat1x2i32(vec2i32(1,2)) * mat1x2i32(vec2i32(1,2)); }" => "incompatible matrix operation";
    mat_wrong_vector_dimensions: "fn main() { mat1x2i32(vec2i32(1,2)) * vec2i32(1,2); }" => "incompatible matrix operation";
    mat_wrong_left_vector_dimensions: "fn main() { vec1i32(1) * mat1x2i32(vec2i32(1,2)); }" => "incompatible matrix operation";
    mat_wrong_scalar_type: "fn main() { mat1x1i32(vec1i32(1)) * 2.0; }" => "incompatible matrix operation";
    mat_wrong_add_dimensions: "fn main() { mat1x1i32(vec1i32(1)) + mat1x2i32(vec2i32(1,2)); }" => "incompatible matrix operation";
    mat_divide_matrix: "fn main() { let m = mat1x1i32(vec1i32(1)); m / m; }" => "incompatible matrix operation";
    mat_scalar_div_matrix: "fn main() { 2 / mat1x1i32(vec1i32(1)); }" => "incompatible matrix operation";
    mat_compound_shape_change: "fn main() { let mut m = mat1x2i32(vec2i32(1,2)); m *= mat2x1i32(vec1i32(1),vec1i32(2)); }" => "type mismatch";
    mat_missing_return: "fn main() -> mat1x1 {}" => "return type mismatch";
    mat_zero_dimension: "fn main(m: mat0x2) {}" => "cannot determine type";
    mat_unsupported_component_width: "fn main(m: mat2x2f16) {}" => "cannot determine type";
    vec_constructor_arity: "fn main() { vec3(1.0, 2.0); }" => "expects 3 components, found 2";
    vec_constructor_type: "fn main() { vec3(1.0, 2, 3.0); }" => "type mismatch";
    vec_constructor_scalar_width: "fn main() { vec2i16(1, 2); }" => "type mismatch";
    vec_wrong_component: "fn main() { vec2(1.0, 2.0).z; }" => "has no component `z`";
    vec_unknown_component: "fn main() { vec3(1.0, 2.0, 3.0).r; }" => "has no component `r`";
    vec_immutable: "fn main() { let v = vec2i32(1, 2); v.x = 7; }" => "immutable";
    vec_component_type: "fn main() { let mut v = vec2i32(1, 2); v.x = 7.0; }" => "type mismatch";
    vec_dimension_mismatch: "fn main() { vec2i32(1, 2) + vec3i32(1, 2, 3); }" => "type mismatch";
    vec_type_mismatch: "fn main() { vec2i32(1, 2) + vec2(1.0, 2.0); }" => "type mismatch";
    vec_scalar_type_mismatch: "fn main() { vec2(1.0, 2.0) * 2; }" => "type mismatch";
    vec_left_scalar_type_mismatch: "fn main() { 2 * vec2(1.0, 2.0); }" => "type mismatch";
    vec_vector_product: "fn main() { vec2i32(1, 2) * vec2i32(3, 4); }" => "vectors support";
    vec_vector_division: "fn main() { vec2i32(1, 2) / vec2i32(3, 4); }" => "vectors support";
    vec_scalar_div_vector: "fn main() { 2 / vec2i32(1, 2); }" => "vectors support";
    vec_add_scalar: "fn main() { vec2i32(1, 2) + 2; }" => "vectors support";
    vec_compound_type: "fn main() { let mut v = vec2i32(1, 2); v *= 2.0; }" => "type mismatch";
    vec_immutable_compound: "fn main() { let v = vec2i32(1, 2); v *= 2; }" => "immutable";
    vec_zero_dimension: "fn main(v: vec0) {}" => "cannot determine type";
    vec_unsupported_width: "fn main(v: vec2f16) {}" => "cannot determine type";
    vec_missing_return: "fn main() -> vec3 {}" => "return type mismatch";
    vec_bad_argument: "fn main() { f(vec2i32(1, 2)); } fn f(v: vec3i32) {}" => "type mismatch";
    tuple_bad_index: "fn main() { let t = (1,); t.1; }" => "has no element `1`";
    tuple_huge_index: "fn main() { let t = (1,); t.999999999999999999999999999999999; }" => "has no element";
    tuple_named_index: "fn main() { let t = (1,); t.x; }" => "has no element `x`";
    tuple_bad_type: "fn main() { let t: (i32, bool) = (1, 2); }" => "type mismatch";
    tuple_bad_arity: "fn main() { let (a, b) = (1,); }" => "tuple pattern expects 1 elements, found 2";
    tuple_non_tuple_pattern: "fn main() { let (a,) = 1; }" => "tuple pattern requires a tuple";
    tuple_duplicate_binding: "fn main() { let (a, a) = (1, 2); }" => "duplicate tuple binding";
    tuple_refutable_let: "fn main() { let (1,) = (1,); }" => "irrefutable tuple pattern";
    tuple_no_initializer: "fn main() { let (a,): (i32,); }" => "requires an initializer";
    tuple_immutable_field: "fn main() { let t = (1,); t.0 = 2; }" => "immutable";
    tuple_immutable_binding: "fn main() { let (a,) = (1,); a = 2; }" => "immutable";
    tuple_update_type: "fn main() { let mut t = (1,); t.0 = true; }" => "type mismatch";
    tuple_bad_argument: "fn main() { f((1,)); } fn f(t: (i32, bool)) {}" => "type mismatch";
    tuple_bad_return: "fn main() -> (i32,) { (true,) }" => "return type mismatch";
    tuple_missing_return: "fn main() -> (i32,) {}" => "return type mismatch";
    tuple_match_arity: "fn main() { match (1,) { (a, b) => {} } }" => "tuple pattern expects 1 elements, found 2";
    tuple_match_duplicate: "fn main() { match (1, 2) { (a, a) => {} } }" => "duplicate pattern binding";
    tuple_match_non_exhaustive: "fn main() { match (E::A, E::A) { (E::A, _) => {}, (E::B, E::A) => {} } } enum E { A, B }" => "non-exhaustive match";
    tuple_match_unreachable: "fn main() { match (1,) { (_, ) => {}, (a,) => {} } }" => "unreachable match arm";
    tuple_match_scope: "fn main() { match (1,) { (a,) => {} }; a; }" => "cannot resolve path";
    tuple_recursive_type: "fn main() {} struct S { t: (S,) }" => "recursive type";
    tuple_single_type_mismatch: "fn main() { let t: (i32,) = (1); }" => "type mismatch";
    enum_missing_match_arms: "fn main() { match E::A {} } enum E { A }" => "non-exhaustive";
    enum_unreachable_nested: "fn main() { match E::V(I::A) { E::V(_) => {}, E::V(I::A) => {} } } enum E { V(I) } enum I { A, B }" => "unreachable match arm";
    enum_missing_product_case: "fn main() { match E::V(I::A, I::B) { E::V(I::A, _) => {}, E::V(I::B, I::A) => {} } } enum E { V(I, I) } enum I { A, B }" => "non-exhaustive";
    enum_pattern_unknown_field: "fn main() { match (E::V { x: 1 }) { E::V { y } => {} } } enum E { V { x: i32 } }" => "has no field";
    enum_pattern_duplicate_field: "fn main() { match (E::V { x: 1 }) { E::V { x: a, x: b } => {} } } enum E { V { x: i32 } }" => "duplicate pattern field";
    enum_pattern_missing_field: "fn main() { match E::V(1, 2) { E::V(x) => {} } } enum E { V(i32, i32) }" => "pattern expects 2 fields";
    enum_pattern_wrong_shape: "fn main() { match E::V(1) { E::V => {} } } enum E { V(i32) }" => "wrong pattern shape";
    enum_constructor_wrong_shape: "fn main() { E::A(); } enum E { A }" => "not a tuple variant";
    enum_binding_immutable: "fn main() { match E::V(1) { E::V(x) => { x = 2; } } } enum E { V(i32) }" => "immutable";
    enum_wrong_return: "fn f() -> E { F::A } enum E { A } enum F { A }" => "return";
    enum_missing_return: "fn f() -> E {} enum E { A }" => "return";
    enum_not_enum_match: "fn main() { match 1 { _ => {} } }" => "match requires an enum";
    enum_nonexhaustive: "fn main() { match E::A { E::A => {} } } enum E { A, B }" => "non-exhaustive";
    enum_unreachable: "fn main() { match E::A { _ => {}, E::A => {} } } enum E { A }" => "unreachable match arm";
    enum_unknown_variant: "fn main() { E::Missing; } enum E { A }" => "has no variant";
    enum_duplicate_variant: "enum E { A, A }" => "duplicate";
    enum_wrong_payload: "fn main() { E::V(true); } enum E { V(i32) }" => "type mismatch";
    enum_wrong_arity: "fn main() { E::V(1, 2); } enum E { V(i32) }" => "expects 1 fields";
    enum_missing_payload: "fn main() { E::V; } enum E { V(i32) }" => "requires a payload";
    enum_missing_named_field: "fn main() { E::V {}; } enum E { V { x: i32 } }" => "missing field";
    enum_unknown_named_field: "fn main() { E::V { y: 1 }; } enum E { V { x: i32 } }" => "has no field";
    enum_duplicate_named_field: "fn main() { E::V { x: 1, x: 2 }; } enum E { V { x: i32 } }" => "initialized more than once";
    enum_wrong_pattern_type: "fn main() { match E::A { F::A => {} } } enum E { A } enum F { A }" => "type mismatch";
    enum_wrong_arm_type: "fn main() { let x = match E::A { E::A => 1, E::B => true }; } enum E { A, B }" => "type mismatch";
    enum_pattern_scope: "fn main() { match E::V(1) { E::V(x) => {} } x; } enum E { V(i32) }" => "cannot resolve path `x`";
    enum_duplicate_binding: "fn main() { match E::V(1, 2) { E::V(x, x) => {} } } enum E { V(i32, i32) }" => "duplicate pattern binding";
    enum_nested_nonexhaustive: "fn main() { match O::V(I::A) { O::V(I::A) => {} } } enum O { V(I) } enum I { A, B }" => "non-exhaustive";
    enum_recursive: "enum E { V(E) }" => "infinite size";
    enum_struct_recursive: "struct S { e: E } enum E { V(S) }" => "infinite size";
    enum_nominal: "fn main() { let mut x = E::A; x = F::A; } enum E { A } enum F { A }" => "type mismatch";
    struct_variable_is_not_type: "fn main() { let p = 1; let q: p = 2; }" => "cannot determine type";
    struct_break_before_return: "fn make() -> A { loop { break; return A { x: 1 }; } } struct A { x: i32 }" => "return";
    struct_missing_return: "fn make() -> A { } struct A { x: i32 }" => "return";
    struct_wrong_argument: "fn main() { take(B { x: 1 }); } fn take(a: A) {} struct A { x: i32 } struct B { x: i32 }" => "type mismatch";
    struct_wrong_implicit_return: "fn make() -> A { B { x: 1 } } struct A { x: i32 } struct B { x: i32 }" => "return";
    struct_wrong_explicit_return: "fn make() -> A { return B { x: 1 }; } struct A { x: i32 } struct B { x: i32 }" => "return";
    struct_wrong_annotation: "fn main() { let a: A = B { x: 1 }; } struct A { x: i32 } struct B { x: i32 }" => "type mismatch";
    struct_nested_immutable: "fn main() { let o = Outer { p: Point { x: 1 } }; o.p.x = 2; } struct Outer { p: Point } struct Point { x: i32 }" => "immutable";
    struct_duplicate_definition_field: "struct Point { x: i32, x: i32 }" => "duplicate";
    struct_mutual_recursion: "struct A { b: B } struct B { a: A }" => "infinite size";
    struct_unknown_field_type: "struct A { x: Missing }" => "cannot determine type";
    struct_missing_field: "fn main() { let p = Point {}; } struct Point { x: i32 }" => "missing field `x`";
    struct_unknown_field: "fn main() { let p = Point { y: 1 }; } struct Point { x: i32 }" => "has no field `y`";
    struct_duplicate_initializer: "fn main() { let p = Point { x: 1, x: 2 }; } struct Point { x: i32 }" => "initialized more than once";
    struct_field_type: "fn main() { let p = Point { x: true }; } struct Point { x: i32 }" => "type mismatch";
    struct_read_unknown: "fn main() { let p = Point { x: 1 }; p.y; } struct Point { x: i32 }" => "has no field `y`";
    struct_recursive: "struct Point { x: Point }" => "infinite size";
    struct_immutable: "fn main() { let p = Point { x: 1 }; p.x = 2; } struct Point { x: i32 }" => "immutable";
    struct_nominal_types: "fn main() { let mut a = A { x: 1 }; a = B { x: 2 }; } struct A { x: i32 } struct B { x: i32 }" => "type mismatch";
    break_outside_loop: "fn main() { break; }" => "only allowed inside a loop";
    continue_outside_loop: "fn main() { continue; }" => "only allowed inside a loop";
    nested_function_continue: "fn main() { loop { fn nested() { continue; } break; } }" => "only allowed inside a loop";
    negative_repeat: "fn main() { let a = [1; -1]; }" => "array repeat count";
    overflowing_repeat: "fn main() { let a = [1; 4294967296u64]; }" => "array repeat count";
    non_iterable: "fn main() { for x in 1 { } }" => "is not iterable";
    mixed_range_types: "fn main() { for x in 0i8..3i32 { } }" => "type mismatch";
    float_range: "fn main() { for x in 0.0..3.0 { } }" => "range endpoints must be integers";
    mixed_array_types: "fn main() { for x in [1, true] { } }" => "type mismatch";
    binding_outside_loop: "fn main() { for x in 0..3 { } x; }" => "cannot resolve path `x`";
    while_break_value: "fn main() { while true { break 1; } }" => "only `loop` may return a value";
    for_break_value: "fn main() { for x in 0..3 { break 1; } }" => "only `loop` may return a value";
    mixed_break_types: "fn main() { let x = loop { if true { break 1; } break true; }; }" => "type mismatch";
    nested_function_break: "fn main() { loop { fn nested() { break; } break; } }" => "only allowed inside a loop";
    nested_function_capture: "fn main() { let x = 1; fn nested() { x; } }" => "cannot resolve path `x`";
    missing_for_binding: "fn main() { for in 0..3 { } }" => "binding pattern";
    non_literal_repeat: "fn main() { let n = 3; for x in [1; n] { } }" => "array repeat count";
}

#[test]
fn ffi_null_arguments_are_rejected() {
    use core::ptr::{null, null_mut};
    let mut engine = MusubuEngine::new();
    // Nulls are explicitly handled; the non-null engine is exclusively borrowed.
    unsafe {
        assert!(!crate::init(null_mut()));
        crate::uninit(null_mut());
        assert!(!crate::compile(null_mut(), null(), 0));
        assert!(!crate::compile(&mut engine, null(), 0));
    }
    assert!(
        engine
            .compile_error()
            .contains("source pointer must not be null")
    );
    // Null arguments are explicitly accepted by these APIs as invalid input.
    unsafe {
        let mut len = 99;
        assert!(crate::get_compile_error(null(), &mut len).is_null());
        assert_eq!(len, 0);
        assert!(crate::get_compile_error(&engine, null_mut()).is_null());
        assert!(!crate::compile_with_filename(
            null_mut(),
            null(),
            0,
            null(),
            0
        ));
        let valid = "fn main() {}";
        assert!(!crate::compile_with_filename(
            &mut engine,
            valid.as_ptr().cast(),
            valid.len(),
            null(),
            0,
        ));
        assert!(engine.compile_error().contains("must not be null"));
    }
}

#[test]
fn ffi_compile_recovers_after_oversized_inputs_using_exact_byte_ranges() {
    let mut engine = MusubuEngine::new();
    let source = b"fn f() -> i32 { 9 }@trailing garbage";
    let valid_source = b"fn f() -> i32 { 9 }";
    let filename = "例/関数.musubu";
    let oversized = isize::MAX as usize + 1;
    for named in [false, true] {
        unsafe {
            assert!(!crate::compile(
                &mut engine,
                source.as_ptr().cast(),
                oversized
            ));
            assert!(!engine.compile_error().is_empty());
            let success = if named {
                crate::compile_with_filename(
                    &mut engine,
                    source.as_ptr().cast(),
                    valid_source.len(),
                    filename.as_ptr().cast(),
                    filename.len(),
                )
            } else {
                crate::compile(&mut engine, source.as_ptr().cast(), valid_source.len())
            };
            assert!(success, "{}", engine.compile_error());
            let mut length = usize::MAX;
            assert!(crate::get_compile_error(&engine, &mut length).is_null());
            assert_eq!(length, 0);
        }
        let id = engine.get_function_id("musubu::f").unwrap();
        assert!(matches!(
            engine.run_function(id, vec![]),
            Ok(Some(Value::Integer(Integer::Int32(9))))
        ));
    }
}

#[test]
fn ffi_oversized_compile_inputs_preserve_program() {
    let mut engine = MusubuEngine::new();
    assert!(compile(&mut engine, "fn f() -> i32 { 7 }"));
    let token = engine.get_function_token("musubu::f").unwrap();
    let bytes = b"x";
    for length in [isize::MAX as usize + 1, usize::MAX] {
        // Oversized lengths are rejected without reading the supplied live pointer.
        unsafe {
            assert!(!crate::compile(&mut engine, bytes.as_ptr().cast(), length));
            assert!(engine.compile_error().contains("length is too large"));
            for (code_length, filename_length) in [(length, 1), (1, length)] {
                assert!(!crate::compile_with_filename(
                    &mut engine,
                    bytes.as_ptr().cast(),
                    code_length,
                    bytes.as_ptr().cast(),
                    filename_length,
                ));
                assert!(engine.compile_error().contains("length is too large"));
                assert_eq!(engine.token_function(token), Some(token.function));
            }
        }
    }
    assert!(matches!(
        engine.run_function(token.function, vec![]),
        Ok(Some(Value::Integer(Integer::Int32(7))))
    ));
}

#[test]
fn ffi_invalid_utf8_is_rejected() {
    let mut engine = MusubuEngine::new();
    let invalid = [0xffu8];
    // Invalid UTF-8 still occupies a valid, live byte range independent of the engine.
    unsafe {
        assert!(!crate::compile(
            &mut engine,
            invalid.as_ptr().cast(),
            invalid.len()
        ));
    }
    assert!(engine.compile_error().contains("source is not valid UTF-8"));
    let source = "fn main() {}";
    // Both input slices and the engine are valid for the duration of the call.
    unsafe {
        assert!(!crate::compile_with_filename(
            &mut engine,
            source.as_ptr().cast(),
            source.len(),
            invalid.as_ptr().cast(),
            invalid.len(),
        ));
    }
    assert!(
        engine
            .compile_error()
            .contains("filename is not valid UTF-8")
    );
}

#[test]
fn ffi_engine_lifecycle_and_empty_diagnostic() {
    let mut engine = core::ptr::null_mut();
    // The output is writable and owns no existing engine.
    assert!(unsafe { crate::init(&mut engine) });
    assert!(!engine.is_null());
    let mut len = 99;
    // init returned a live engine; it is destroyed only after the borrowed result is checked.
    unsafe {
        assert!(crate::get_compile_error(engine, &mut len).is_null());
        crate::uninit(engine);
    }
    assert_eq!(len, 0);
}

#[test]
fn later_failure_replaces_previous_diagnostic() {
    let mut engine = MusubuEngine::new();
    assert!(!compile_with_filename(
        &mut engine,
        "first.msb",
        "fn main() { missing; }"
    ));
    assert!(engine.compile_error().contains("first.msb"));
    assert!(!compile_with_filename(
        &mut engine,
        "second.msb",
        "fn main() { break; }"
    ));
    assert!(engine.compile_error().contains("second.msb"));
    assert!(!engine.compile_error().contains("first.msb"));
    assert!(!engine.compile_error().contains("missing"));
}

#[test]
fn ffi_diagnostic_is_readable_and_cleared_after_success() {
    let mut engine = MusubuEngine::new();
    let source = "fn main() {\n    for x in 1 { }\n}";
    let filename = "tests/ffi.msb";
    // All buffers and the engine remain live throughout each FFI call.
    unsafe {
        assert!(!crate::compile_with_filename(
            &mut engine,
            source.as_ptr().cast(),
            source.len(),
            filename.as_ptr().cast(),
            filename.len(),
        ));
        let mut len = 0;
        let error = crate::get_compile_error(&engine, &mut len);
        assert!(!error.is_null());
        let bytes = core::slice::from_raw_parts(error.cast::<u8>(), len);
        let diagnostic = core::str::from_utf8(bytes).unwrap();
        assert_eq!(diagnostic, engine.compile_error());
        assert!(diagnostic.contains("--> tests/ffi.msb:2:"), "{diagnostic}");
        assert!(diagnostic.contains("for x in 1 { }"), "{diagnostic}");
        assert!(diagnostic.contains('^'), "{diagnostic}");

        let valid = "fn main() {}";
        assert!(crate::compile(
            &mut engine,
            valid.as_ptr().cast(),
            valid.len()
        ));
        assert!(crate::get_compile_error(&engine, &mut len).is_null());
        assert_eq!(len, 0);
    }
}
