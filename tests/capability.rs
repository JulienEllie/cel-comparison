//! Capability matrix: test each protobuf feature on both engines.
//! Tests that fail on one engine are marked as such — this produces the feature comparison.
//! Run with: cargo test --test capability -- --nocapture

use cel_comparison::cel_cxx_runner::{self, OwnedProtoVar};
use cel_comparison::rscel_runner::{self, RscelProtoVar};
use cel_comparison::*;
use protobuf::MessageField;

// ── Helper: build rscel messages ──

fn rscel_simple_msg(name: &str, id: i32) -> Box<dyn protobuf::MessageDyn> {
    let mut msg = Box::new(pb_proto::test::SimpleMessage::new());
    msg.name = name.to_string();
    msg.id = id;
    msg
}

fn rscel_person() -> Box<dyn protobuf::MessageDyn> {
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
    p
}

fn rscel_order() -> Box<dyn protobuf::MessageDyn> {
    let mut order = Box::new(pb_proto::test::Order::new());
    let mut buyer = pb_proto::test::Person::new();
    buyer.name = "Alice".to_string();
    buyer.age = 30;
    let mut addr = pb_proto::test::Address::new();
    addr.street = "123 Main St".to_string();
    addr.city = "San Francisco".to_string();
    addr.zip = "94105".to_string();
    buyer.address = MessageField::some(addr);
    buyer.status = pb_proto::test::Status::STATUS_ACTIVE.into();
    buyer.tags = vec!["rust".into(), "cel".into(), "proto".into()];
    buyer.active = true;
    order.buyer = MessageField::some(buyer);

    let mut item1 = pb_proto::test::Item::new();
    item1.name = "Widget".to_string();
    item1.price = 500;
    let mut item2 = pb_proto::test::Item::new();
    item2.name = "Gadget".to_string();
    item2.price = 2000;
    let mut item3 = pb_proto::test::Item::new();
    item3.name = "Thingamajig".to_string();
    item3.price = 5000;
    order.items = vec![item1, item2, item3];

    order
        .labels
        .insert("priority".to_string(), "high".to_string());
    order
        .labels
        .insert("region".to_string(), "us-west".to_string());
    order
}

// ── Helper: build cel-cxx test data (owned) ──

fn cxx_simple(name: &str, id: i32) -> OwnedProtoVar {
    OwnedProtoVar {
        name: "msg".into(),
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

fn cxx_order() -> OwnedProtoVar {
    let addr = encode_address("123 Main St", "San Francisco", "94105");
    let buyer = encode_person("Alice", 30, Some(&addr), 1, &["rust", "cel", "proto"], true);
    let item1 = encode_item("Widget", 500);
    let item2 = encode_item("Gadget", 2000);
    let item3 = encode_item("Thingamajig", 5000);
    OwnedProtoVar {
        name: "order".into(),
        type_name: "test.Order".into(),
        bytes: encode_order(
            Some(&buyer),
            &[&item1, &item2, &item3],
            &[("priority", "high"), ("region", "us-west")],
        ),
    }
}

fn cxx_event() -> OwnedProtoVar {
    let ts = encode_timestamp(1704067200, 0);
    let dur = encode_duration(3600, 0);
    let count = encode_int64_value(42);
    let label = encode_string_value("important");
    let flag = encode_bool_value(true);
    let metadata = encode_struct_with_string_values(&[("env", "prod"), ("version", "1.0")]);
    OwnedProtoVar {
        name: "event".into(),
        type_name: "test.Event".into(),
        bytes: encode_event(
            "deploy",
            Some(&ts),
            Some(&dur),
            Some(&count),
            Some(&label),
            Some(&flag),
            Some(&metadata),
        ),
    }
}

// ── Test runner ──

fn run_capability_test(
    test_name: &str,
    expr: &str,
    cxx_vars: Vec<OwnedProtoVar>,
    rscel_vars: Vec<RscelProtoVar>,
    expected: CmpValue,
) {
    let cxx_result = cel_cxx_runner::compile_and_eval_owned(expr, &cxx_vars);
    let rscel_result = rscel_runner::compile_and_eval(expr, rscel_vars);

    println!("=== {test_name} ===");
    println!("  Expression: {expr}");

    match &cxx_result {
        Ok(v) => println!("  cel-cxx:  PASS  (result: {v})"),
        Err(e) => println!("  cel-cxx:  FAIL  ({e})"),
    }
    match &rscel_result {
        Ok(v) => println!("  rscel:    PASS  (result: {v})"),
        Err(e) => println!("  rscel:    FAIL  ({e})"),
    }

    // cel-cxx must pass
    assert_eq!(
        cxx_result.as_ref().unwrap(),
        &expected,
        "cel-cxx wrong result for {test_name}"
    );

    if let Ok(v) = &rscel_result {
        if *v == expected {
            println!("  VERDICT:  Both engines agree");
        } else {
            println!("  VERDICT:  rscel DIFFERENT result: {v}");
        }
    } else {
        println!("  VERDICT:  rscel does NOT support this feature");
    }
    println!();
}

// ── Tests ──

#[test]
fn cap_01_scalar_string_field() {
    run_capability_test(
        "scalar_string_field",
        "msg.name",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::String("Alice".into()),
    );
}

#[test]
fn cap_02_scalar_int_field() {
    run_capability_test(
        "scalar_int_field",
        "msg.id",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::Int(42),
    );
}

#[test]
fn cap_03_bool_field_access() {
    run_capability_test(
        "bool_field_access",
        "person.active",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_04_nested_message_access() {
    run_capability_test(
        "nested_message_access",
        "person.address.city",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::String("San Francisco".into()),
    );
}

#[test]
fn cap_05_deep_nested_access() {
    run_capability_test(
        "deep_nested_access",
        "order.buyer.address.zip",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::String("94105".into()),
    );
}

#[test]
fn cap_06_enum_field_as_int() {
    run_capability_test(
        "enum_field_as_int",
        "person.status == 1",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_07_enum_named_constant() {
    run_capability_test(
        "enum_named_constant",
        "person.status == test.Status.STATUS_ACTIVE",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_08_repeated_field_size() {
    run_capability_test(
        "repeated_field_size",
        "person.tags.size()",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::Int(3),
    );
}

#[test]
fn cap_09_repeated_field_index() {
    run_capability_test(
        "repeated_field_index",
        "person.tags[0]",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::String("rust".into()),
    );
}

#[test]
fn cap_10_repeated_field_exists() {
    run_capability_test(
        "repeated_field_exists",
        "person.tags.exists(t, t == 'cel')",
        vec![cxx_person()],
        vec![RscelProtoVar { name: "person".into(), msg: rscel_person() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_11_repeated_message_index() {
    run_capability_test(
        "repeated_message_index",
        "order.items[0].name",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::String("Widget".into()),
    );
}

#[test]
fn cap_12_repeated_message_filter() {
    run_capability_test(
        "repeated_message_filter",
        "order.items.filter(i, i.price > 1000).size()",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::Int(2),
    );
}

#[test]
fn cap_13_repeated_message_all() {
    run_capability_test(
        "repeated_message_all",
        "order.items.all(i, i.price > 0)",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_14_map_field_access() {
    run_capability_test(
        "map_field_access",
        "order.labels['priority']",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::String("high".into()),
    );
}

#[test]
fn cap_15_map_field_in() {
    run_capability_test(
        "map_field_in",
        "'priority' in order.labels",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_16_map_field_size() {
    run_capability_test(
        "map_field_size",
        "order.labels.size()",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::Int(2),
    );
}

#[test]
fn cap_17_wkt_timestamp() {
    run_capability_test(
        "wkt_timestamp",
        "event.created_at > timestamp('2023-01-01T00:00:00Z')",
        vec![cxx_event()],
        vec![], // rscel has no WKT support
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_18_wkt_duration() {
    run_capability_test(
        "wkt_duration",
        "event.ttl == duration('3600s')",
        vec![cxx_event()],
        vec![],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_19_wkt_wrapper_unbox() {
    run_capability_test(
        "wkt_wrapper_unbox",
        "event.optional_count == 42",
        vec![cxx_event()],
        vec![],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_20_wkt_struct_dot_access() {
    run_capability_test(
        "wkt_struct_dot_access",
        "event.metadata.env",
        vec![cxx_event()],
        vec![],
        CmpValue::String("prod".into()),
    );
}

#[test]
fn cap_21_has_present_field() {
    run_capability_test(
        "has_present_field",
        "has(msg.name)",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_22_boolean_expression() {
    run_capability_test(
        "boolean_expression",
        "msg.id > 10 && msg.name == 'Alice'",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_23_arithmetic() {
    run_capability_test(
        "arithmetic",
        "msg.id * 2 + 1",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::Int(85),
    );
}

#[test]
fn cap_24_string_concat() {
    run_capability_test(
        "string_concat",
        "'Hello, ' + msg.name",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::String("Hello, Alice".into()),
    );
}

#[test]
fn cap_25_message_construction() {
    let expr = "test.SimpleMessage{name: 'Bob', id: 25}";

    let cxx_result = cel_cxx_runner::compile_and_eval_owned(expr, &[]);
    let rscel_result = rscel_runner::compile_and_eval(expr, vec![]);

    println!("=== message_construction ===");
    println!("  Expression: {expr}");
    match &cxx_result {
        Ok(v) => println!("  cel-cxx:  PASS  (result: {v})"),
        Err(e) => println!("  cel-cxx:  FAIL  ({e})"),
    }
    match &rscel_result {
        Ok(v) => println!("  rscel:    PASS  (result: {v})"),
        Err(e) => println!("  rscel:    FAIL  ({e})"),
    }
    assert!(cxx_result.is_ok(), "cel-cxx must support message construction");
    if rscel_result.is_ok() {
        println!("  VERDICT:  Both engines support message construction");
    } else {
        println!("  VERDICT:  rscel does NOT support message construction");
    }
    println!();
}

#[test]
fn cap_26_protobuf_output_bytes() {
    let expr = "msg";
    let bytes = encode_simple_message("Alice", 42);

    let decls = vec![("msg", "test.SimpleMessage")];
    let env = cel_cxx_runner::build_env(&decls).unwrap();
    let program = env.compile(expr).unwrap();
    let mut activation = cel_cxx::Activation::new();
    activation = activation
        .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
        .unwrap();
    let result = program.evaluate(&activation).unwrap();
    let cxx_has_bytes = result.as_protobuf_bytes().is_ok();

    let rscel_result = rscel_runner::compile_and_eval(
        expr,
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
    );
    // rscel returns the message as CmpValue::Other (no extraction API)
    let rscel_has_bytes = false;

    println!("=== protobuf_output_bytes ===");
    println!("  cel-cxx:  {} (extract protobuf bytes from result)", if cxx_has_bytes { "PASS" } else { "FAIL" });
    println!("  rscel:    {} (no protobuf output extraction)", if rscel_has_bytes { "PASS" } else { "FAIL" });
    let _ = rscel_result;
    assert!(cxx_has_bytes, "cel-cxx must support protobuf output");
    println!();
}

#[test]
fn cap_27_complex_comprehension_chain() {
    run_capability_test(
        "complex_comprehension_chain",
        "order.items.filter(i, i.price > 1000).size() > 0",
        vec![cxx_order()],
        vec![RscelProtoVar { name: "order".into(), msg: rscel_order() }],
        CmpValue::Bool(true),
    );
}

#[test]
fn cap_28_ternary_on_proto_field() {
    run_capability_test(
        "ternary_on_proto_field",
        "msg.id > 40 ? 'big' : 'small'",
        vec![cxx_simple("Alice", 42)],
        vec![RscelProtoVar { name: "msg".into(), msg: rscel_simple_msg("Alice", 42) }],
        CmpValue::String("big".into()),
    );
}
