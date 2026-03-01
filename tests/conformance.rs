//! Conformance tests: verify that both engines produce identical results
//! for protobuf features they both support.
//! Run with: cargo test --test conformance

use cel_comparison::cel_cxx_runner::{self, OwnedProtoVar};
use cel_comparison::rscel_runner::{self, RscelProtoVar};
use cel_comparison::*;

// ── Helpers ──

fn cxx_simple(name: &str, id: i32) -> OwnedProtoVar {
    OwnedProtoVar {
        name: "msg".into(),
        type_name: "test.SimpleMessage".into(),
        bytes: encode_simple_message(name, id),
    }
}

fn cxx_simple_named(var_name: &str, name: &str, id: i32) -> OwnedProtoVar {
    OwnedProtoVar {
        name: var_name.into(),
        type_name: "test.SimpleMessage".into(),
        bytes: encode_simple_message(name, id),
    }
}

fn cxx_person() -> OwnedProtoVar {
    let addr = encode_address("123 Main St", "San Francisco", "94105");
    OwnedProtoVar {
        name: "person".into(),
        type_name: "test.Person".into(),
        bytes: encode_person("Alice", 30, Some(&addr), 1, &["rust", "cel", "proto"], true),
    }
}

fn rscel_simple(name: &str, id: i32) -> RscelProtoVar {
    let mut msg = Box::new(pb_proto::test::SimpleMessage::new());
    msg.name = name.to_string();
    msg.id = id;
    RscelProtoVar {
        name: "msg".into(),
        msg,
    }
}

fn rscel_simple_named(var_name: &str, name: &str, id: i32) -> RscelProtoVar {
    let mut msg = Box::new(pb_proto::test::SimpleMessage::new());
    msg.name = name.to_string();
    msg.id = id;
    RscelProtoVar {
        name: var_name.into(),
        msg,
    }
}

fn rscel_person() -> RscelProtoVar {
    use protobuf::MessageField;
    let mut p = Box::new(pb_proto::test::Person::new());
    p.name = "Alice".to_string();
    p.age = 30;
    let mut addr = pb_proto::test::Address::new();
    addr.street = "123 Main St".to_string();
    addr.city = "San Francisco".to_string();
    addr.zip = "94105".to_string();
    p.address = MessageField::some(addr);
    p.status = pb_proto::test::Status::STATUS_ACTIVE.into();
    p.tags = vec!["rust".into(), "cel".into(), "proto".into()];
    p.active = true;
    RscelProtoVar {
        name: "person".into(),
        msg: p,
    }
}

/// Run a CEL expression on both engines and assert identical results.
fn assert_both_agree(
    expr: &str,
    cxx_vars: Vec<OwnedProtoVar>,
    rscel_vars: Vec<RscelProtoVar>,
    expected: CmpValue,
) {
    let cxx_result = cel_cxx_runner::compile_and_eval_owned(expr, &cxx_vars);
    let rscel_result = rscel_runner::compile_and_eval(expr, rscel_vars);

    let cxx_val = cxx_result.unwrap_or_else(|e| panic!("cel-cxx failed on '{expr}': {e}"));
    let rscel_val = rscel_result.unwrap_or_else(|e| panic!("rscel failed on '{expr}': {e}"));

    assert_eq!(cxx_val, expected, "cel-cxx wrong result for '{expr}'");
    assert_eq!(rscel_val, expected, "rscel wrong result for '{expr}'");
}

// ── Tests ──

#[test]
fn conformance_string_field() {
    assert_both_agree(
        "msg.name",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::String("Alice".into()),
    );
}

#[test]
fn conformance_int_field() {
    assert_both_agree(
        "msg.id",
        vec![cxx_simple("Bob", 99)],
        vec![rscel_simple("Bob", 99)],
        CmpValue::Int(99),
    );
}

#[test]
fn conformance_boolean_expression() {
    assert_both_agree(
        "msg.id > 10 && msg.name == 'Alice'",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Bool(true),
    );
}

#[test]
fn conformance_boolean_expression_false() {
    assert_both_agree(
        "msg.id > 100",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Bool(false),
    );
}

#[test]
fn conformance_arithmetic() {
    assert_both_agree(
        "msg.id * 2 + 1",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Int(85),
    );
}

#[test]
fn conformance_string_concat() {
    assert_both_agree(
        "'Hello, ' + msg.name",
        vec![cxx_simple("World", 1)],
        vec![rscel_simple("World", 1)],
        CmpValue::String("Hello, World".into()),
    );
}

#[test]
fn conformance_ternary() {
    assert_both_agree(
        "msg.id > 50 ? 'high' : 'low'",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::String("low".into()),
    );
}

#[test]
fn conformance_nested_field_access() {
    assert_both_agree(
        "person.address.city",
        vec![cxx_person()],
        vec![rscel_person()],
        CmpValue::String("San Francisco".into()),
    );
}

#[test]
fn conformance_enum_int_comparison() {
    assert_both_agree(
        "person.status == 1",
        vec![cxx_person()],
        vec![rscel_person()],
        CmpValue::Bool(true),
    );
}

#[test]
fn conformance_default_value_int() {
    assert_both_agree(
        "msg.id",
        vec![cxx_simple("Alice", 0)],
        vec![rscel_simple("Alice", 0)],
        CmpValue::Int(0),
    );
}

#[test]
fn conformance_multiple_vars() {
    let expr = "a.id + b.id";

    let cxx_result = cel_cxx_runner::compile_and_eval_owned(
        expr,
        &[cxx_simple_named("a", "A", 10), cxx_simple_named("b", "B", 20)],
    );
    let rscel_result = rscel_runner::compile_and_eval(
        expr,
        vec![rscel_simple_named("a", "A", 10), rscel_simple_named("b", "B", 20)],
    );

    assert_eq!(cxx_result.unwrap(), CmpValue::Int(30));
    assert_eq!(rscel_result.unwrap(), CmpValue::Int(30));
}

#[test]
fn conformance_string_size() {
    // NOTE: rscel returns UInt for size(), cel-cxx returns Int.
    // This is a known semantic difference between the two engines.
    let expr = "msg.name.size()";
    let cxx_result = cel_cxx_runner::compile_and_eval_owned(expr, &[cxx_simple("Hello", 1)]);
    let rscel_result = rscel_runner::compile_and_eval(expr, vec![rscel_simple("Hello", 1)]);
    assert_eq!(cxx_result.unwrap(), CmpValue::Int(5), "cel-cxx: size() returns Int");
    assert_eq!(rscel_result.unwrap(), CmpValue::Uint(5), "rscel: size() returns UInt (known difference)");
}

#[test]
fn conformance_string_contains() {
    assert_both_agree(
        "msg.name.contains('lic')",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Bool(true),
    );
}

#[test]
fn conformance_string_starts_with() {
    assert_both_agree(
        "msg.name.startsWith('Al')",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Bool(true),
    );
}

#[test]
fn conformance_or_short_circuit() {
    assert_both_agree(
        "msg.id == 42 || msg.id == 99",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Bool(true),
    );
}

#[test]
fn conformance_negation() {
    assert_both_agree(
        "!(msg.id == 99)",
        vec![cxx_simple("Alice", 42)],
        vec![rscel_simple("Alice", 42)],
        CmpValue::Bool(true),
    );
}
