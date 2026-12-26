use super::*;

fn call_token(engine: &mut MusubuEngine, token: &MusubuFunctionToken) -> Result<Owned, String> {
    receive(engine, |e, out| unsafe {
        call_function_value_by_token(e, token, ptr::null(), 0, out)
    })
}

#[test]
fn token_validation_preserves_borrowed_diagnostic_buffers() {
    let mut engine = engine("fn f() {}");
    let mut token = MusubuFunctionToken::default();
    assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
    engine.set_compile_error(String::from("compile: 日本語"));
    engine.set_runtime_error(String::from("runtime: 日本語"));
    let mut compile_length = 0;
    let mut runtime_length = 0;
    let compile_pointer = unsafe { crate::get_compile_error(&engine, &mut compile_length) };
    let runtime_pointer = unsafe { crate::get_runtime_error(&engine, &mut runtime_length) };
    assert!(!compile_pointer.is_null());
    assert!(!runtime_pointer.is_null());
    for _ in 0..3 {
        assert!(unsafe { is_function_token_valid(&engine, &token) });
        assert!(!unsafe { is_function_token_valid(&engine, &MusubuFunctionToken::default()) });
        assert_eq!(
            unsafe { crate::get_compile_error(&engine, &mut compile_length) },
            compile_pointer
        );
        assert_eq!(
            unsafe { crate::get_runtime_error(&engine, &mut runtime_length) },
            runtime_pointer
        );
        assert_eq!(
            unsafe { slice::from_raw_parts(compile_pointer.cast::<u8>(), compile_length) },
            "compile: 日本語".as_bytes()
        );
        assert_eq!(
            unsafe { slice::from_raw_parts(runtime_pointer.cast::<u8>(), runtime_length) },
            "runtime: 日本語".as_bytes()
        );
    }
}

#[test]
fn tokens_cannot_rebind_to_reordered_or_reintroduced_functions() {
    let mut engine = engine("fn a() -> i32 { 1 } fn b() -> i32 { 2 }");
    let mut a = MusubuFunctionToken::default();
    let mut b = MusubuFunctionToken::default();
    assert!(unsafe { get_function_token(&mut engine, b"a".as_ptr().cast(), 1, &mut a) });
    assert!(unsafe { get_function_token(&mut engine, b"b".as_ptr().cast(), 1, &mut b) });
    for source in ["", "fn b() -> i32 { 20 } fn a() -> i32 { 10 }"] {
        assert!(compile(&mut engine, source));
        for token in [&a, &b] {
            assert!(!unsafe { is_function_token_valid(&engine, token) });
            assert!(call_token(&mut engine, token).is_err());
        }
    }
    let result = call(&mut engine, "a", &[]).unwrap();
    assert_eq!(read_scalar(&mut engine, &result).signed_value, 10);
    let result = call(&mut engine, "b", &[]).unwrap();
    assert_eq!(read_scalar(&mut engine, &result).signed_value, 20);
}

#[test]
fn scalar_getter_rejects_aggregates_without_changing_output() {
    let mut engine = MusubuEngine::new();
    let vector = vector(&mut engine, &[integer(1), integer(2)]);
    let matrix = matrix(&mut engine, &[&vector]);
    let enumeration = enumeration(&mut engine, "E", "V", &[&matrix]);
    for handle in [&vector, &matrix, &enumeration] {
        let mut output = integer(123);
        assert!(!unsafe { value_get_scalar(&mut engine, handle.0, &mut output) });
        assert_eq!(output.kind, MusubuValue::I32);
        assert_eq!(output.signed_value, 123);
        assert_eq!(output.unsigned_value, 0);
        assert_eq!(output.float_value, 0.0);
        assert_eq!(engine.runtime_error(), "value is not a scalar");
    }
}

#[test]
fn token_validation_is_read_only_and_rejects_invalid_inputs() {
    let mut engine = engine("fn f() { loop {} }");
    let mut other = MusubuEngine::new();
    assert!(compile(&mut other, "fn f() -> i32 { 9 }"));
    let mut token = MusubuFunctionToken::default();
    assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
    engine.set_runtime_error(String::from("preserved runtime diagnostic"));
    engine.set_compile_error(String::from("preserved compile diagnostic"));
    let missing = MusubuFunctionToken {
        function: usize::MAX,
        ..token
    };
    unsafe {
        assert!(is_function_token_valid(&engine, &token));
        assert!(!is_function_token_valid(&other, &token));
        assert!(!is_function_token_valid(&engine, &missing));
        assert!(!is_function_token_valid(
            &engine,
            &MusubuFunctionToken::default()
        ));
        assert!(!is_function_token_valid(ptr::null(), &token));
        assert!(!is_function_token_valid(&engine, ptr::null()));
        assert!(!is_function_token_valid(ptr::null(), ptr::null()));
    }
    assert_eq!(engine.runtime_error(), "preserved runtime diagnostic");
    assert_eq!(engine.compile_error(), "preserved compile diagnostic");
    assert_eq!(
        call_token(&mut other, &token).unwrap_err(),
        "stale or foreign function token"
    );
    let null_token = receive(&mut engine, |e, out| unsafe {
        call_function_value_by_token(e, ptr::null(), ptr::null(), 0, out)
    });
    assert_eq!(null_token.unwrap_err(), "token must not be null");
}

#[test]
fn rejected_source_keeps_previous_program_and_token() {
    let mut engine = engine("fn f() -> i32 { 41 }");
    let mut token = MusubuFunctionToken::default();
    assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
    let invalid_type = format!("fn f(x: {}i32) {{}}", "vec2mat2x2".repeat(1024));
    for source in [
        invalid_type.as_str(),
        "fn f(x: Callback(i32)) {}",
        "fn f() -> i32() {}",
        "fn f(x: Callback::()) {}",
        "fn f() -> i32 {}",
        "fn f() -> i32 { if true { 42 } }",
        "fn f() -> i32 { let x: i32; x }",
    ] {
        assert!(!unsafe { crate::compile(&mut engine, source.as_ptr().cast(), source.len()) });
        let mut length = 0;
        let diagnostic = unsafe { crate::get_compile_error(&engine, &mut length) };
        assert!(!diagnostic.is_null());
        let diagnostic = unsafe { slice::from_raw_parts(diagnostic.cast::<u8>(), length) };
        let diagnostic = str::from_utf8(diagnostic).unwrap();
        assert!(diagnostic.contains("error:"));
        if source.contains("Callback") || source.contains("i32()") {
            assert!(
                diagnostic.contains("function-style type paths"),
                "{diagnostic}"
            );
        }
        assert!(diagnostic.contains("<input>:1:"));
        assert!(diagnostic.contains('^'));
        let result = call_token(&mut engine, &token).unwrap();
        assert_eq!(read_scalar(&mut engine, &result).signed_value, 41);
    }
}

#[test]
fn excessive_nesting_is_a_located_error_and_does_not_invalidate_tokens() {
    let mut engine = engine("fn f() -> i32 { 41 }");
    let mut token = MusubuFunctionToken::default();
    assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
    for (prefix, repeated, suffix) in [
        ("fn f() { ", "!", "true }"),
        ("fn f() { ", "(", "1 }"),
        ("fn f() { ", "{", " }"),
        ("fn f() { ", "if true {} else ", "{} }"),
        ("fn f() { 1", "+1", " }"),
        ("fn f() { a", ".x", " }"),
        ("fn f(x: ", "(", "i32) {}"),
        ("fn f(x: ", "T<", "i32) {}"),
        ("fn f() { let ", "a @ ", "x = 1; }"),
        ("fn f() { match x { ", "E::V(", "y => 0 } }"),
    ] {
        let source = format!("{prefix}{}{suffix}", repeated.repeat(2048));
        assert!(!unsafe { crate::compile(&mut engine, source.as_ptr().cast(), source.len()) });
        let message = engine.compile_error();
        assert!(
            message.contains("syntax nesting limit exceeded"),
            "{prefix}{repeated}"
        );
        assert!(message.contains("<input>:1:") && message.contains('^'));
        let result = call_token(&mut engine, &token).unwrap();
        assert_eq!(read_scalar(&mut engine, &result).signed_value, 41);
    }
    let mut types = (0..128)
        .map(|i| format!("struct T{i} {{ next: T{} }} ", i + 1))
        .collect::<Vec<_>>();
    types.push(String::from("struct T128 { value: i32 }"));
    for _ in 0..2 {
        let source = types.concat();
        assert!(!unsafe { crate::compile(&mut engine, source.as_ptr().cast(), source.len()) });
        assert!(
            engine
                .compile_error()
                .contains("type expansion limit exceeded")
        );
        assert!(unsafe { is_function_token_valid(&engine, &token) });
        types.reverse();
    }
    let wide = format!(
        "enum E {{ A }} fn f(x: ({})) {{ match x {{ _ => {{}} }} }}",
        "E,".repeat(256)
    );
    assert!(!compile(&mut engine, &wide));
    assert!(
        engine
            .compile_error()
            .contains("match coverage nesting limit exceeded")
    );
    let boundary = format!("fn f() -> i32 {{ 1{} }}", "+1".repeat(64));
    assert!(
        compile(&mut engine, &boundary),
        "{}",
        engine.compile_error()
    );
    let flat = format!("fn f() {{ {} }}", "1;".repeat(256));
    assert!(compile(&mut engine, &flat), "{}", engine.compile_error());
}

#[test]
fn failed_calls_preserve_existing_output_and_arguments_for_all_dispatch_modes() {
    let mut engine = engine("fn f(x: i32) -> i32 { 12 / x }");
    let sentinel = scalar(&mut engine, integer(123));
    let zero = scalar(&mut engine, integer(0));
    let wrong = vector(&mut engine, &[integer(1), integer(2)]);
    let mut id = usize::MAX;
    let mut token = MusubuFunctionToken::default();
    unsafe {
        assert!(get_function_id(
            &mut engine,
            b"f".as_ptr().cast(),
            1,
            &mut id
        ));
        assert!(get_function_token(
            &mut engine,
            b"f".as_ptr().cast(),
            1,
            &mut token
        ));
    }
    let cases = [
        vec![],
        pointers(&[&zero]),
        pointers(&[&wrong]),
        pointers(&[&zero, &zero]),
        vec![ptr::null()],
    ];
    for mode in 0..3 {
        for args in &cases {
            let mut output = sentinel.0;
            let success = unsafe {
                match mode {
                    0 => call_function_value(
                        &mut engine,
                        b"f".as_ptr().cast(),
                        1,
                        args.as_ptr(),
                        args.len(),
                        &mut output,
                    ),
                    1 => call_function_value_by_id(
                        &mut engine,
                        id,
                        args.as_ptr(),
                        args.len(),
                        &mut output,
                    ),
                    _ => call_function_value_by_token(
                        &mut engine,
                        &token,
                        args.as_ptr(),
                        args.len(),
                        &mut output,
                    ),
                }
            };
            assert!(!success, "mode={mode} count={}", args.len());
            assert_eq!(output, sentinel.0);
            assert!(!engine.runtime_error().is_empty());
            assert_eq!(read_scalar(&mut engine, &sentinel).signed_value, 123);
            assert_eq!(read_scalar(&mut engine, &zero).signed_value, 0);
            assert_vector(&mut engine, &wrong, &[1, 2]);
        }
    }
    let divisor = scalar(&mut engine, integer(3));
    let result = call(&mut engine, "f", &[&divisor]).unwrap();
    assert!(engine.runtime_error().is_empty());
    assert_eq!(read_scalar(&mut engine, &result).signed_value, 4);
}

#[test]
fn failed_token_lookups_preserve_both_output_fields() {
    let mut engine = engine("fn f() {}");
    let mut token = MusubuFunctionToken {
        program: 123,
        function: 456,
    };
    for name in [&b"missing"[..], &b""[..], &[0xff][..]] {
        assert!(!unsafe {
            get_function_token(&mut engine, name.as_ptr().cast(), name.len(), &mut token)
        });
        assert_eq!((token.program, token.function), (123, 456));
        assert!(!engine.runtime_error().is_empty());
    }
    assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
    assert!(engine.runtime_error().is_empty());
    call_token(&mut engine, &token).unwrap();
}

#[test]
fn tokens_survive_each_failed_compile_stage_but_never_successful_replacement() {
    let mut engine = engine("fn f() -> i32 { 41 } fn removed() {}");
    let mut token = MusubuFunctionToken::default();
    assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
    for source in ["fn f() { @ }", "fn f( {", "fn f() -> i32 { missing }"] {
        assert!(!compile(&mut engine, source));
        let diagnostic = String::from(engine.compile_error());
        assert!(!diagnostic.is_empty());
        assert!(unsafe { is_function_token_valid(&engine, &token) });
        let value = call_token(&mut engine, &token).unwrap();
        assert_eq!(read_scalar(&mut engine, &value).signed_value, 41);
        assert_eq!(engine.compile_error(), diagnostic);
    }
    for expected in [42, 43, 44] {
        assert!(compile(
            &mut engine,
            &format!("fn f() -> i32 {{ {expected} }}")
        ));
        assert!(engine.compile_error().is_empty());
        assert!(!unsafe { is_function_token_valid(&engine, &token) });
        assert!(call_token(&mut engine, &token).is_err());
        assert!(call(&mut engine, "removed", &[]).is_err());
        assert!(unsafe { get_function_token(&mut engine, b"f".as_ptr().cast(), 1, &mut token) });
        assert!(unsafe { is_function_token_valid(&engine, &token) });
        let value = call_token(&mut engine, &token).unwrap();
        assert_eq!(read_scalar(&mut engine, &value).signed_value, expected);
    }
}

#[test]
fn deeply_nested_enum_handles_leave_the_last_valid_input_usable() {
    let mut engine = engine("fn f() {}");
    let mut value = scalar(&mut engine, integer(1));
    for _ in 0..64 {
        value = enumeration(&mut engine, "E", "V", &[&value]);
    }
    let fields = pointers(&[&value]);
    let error = receive(&mut engine, |e, out| unsafe {
        value_create_enum(
            e,
            b"E".as_ptr().cast(),
            1,
            b"V".as_ptr().cast(),
            1,
            fields.as_ptr(),
            1,
            out,
        )
    })
    .unwrap_err();
    assert_eq!(error, "enum nesting limit exceeded");
    assert_eq!(enum_names(&value), (String::from("E"), String::from("V")));
}

#[cfg(panic = "unwind")]
#[test]
fn runtime_unwind_leaves_output_unchanged_and_engine_reusable() {
    let mut engine = engine("fn f() {}");
    let mut output = 7;
    assert!(!unsafe { write_result(&mut engine, &mut output, |_| panic!("simulated failure")) });
    assert_eq!(output, 7);
    assert_eq!(engine.runtime_error(), "error: internal runtime failure");
    call(&mut engine, "f", &[]).unwrap();
    assert!(engine.runtime_error().is_empty());
}
