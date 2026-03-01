//! Production-realistic benchmarks for cel-cxx vs rscel with protobuf I/O.
//!
//! Models the real deployment pattern:
//! - Env/descriptor pool built once at startup
//! - Expressions compiled once and cached (HashMap lookup)
//! - Hot path = bind protobuf input → evaluate → extract result
//!
//! Run: cargo bench

use std::collections::HashMap;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

use cel_comparison::cel_cxx_runner::{self, ProtoVar};
use cel_comparison::rscel_runner::{self, RscelProtoVar};
use cel_comparison::*;

// ── Message builders ──

fn celcxx_simple(name: &str, id: i32) -> Vec<u8> {
    encode_simple_message(name, id)
}

fn rscel_simple(name: &str, id: i32) -> Box<dyn protobuf::MessageDyn> {
    let mut msg = Box::new(pb_proto::test::SimpleMessage::new());
    msg.name = name.to_string();
    msg.id = id;
    msg
}

fn celcxx_person() -> Vec<u8> {
    let addr = encode_address("123 Main St", "San Francisco", "94105");
    encode_person("Alice", 30, Some(&addr), 1, &["rust", "cel", "proto"], true)
}

fn rscel_person() -> Box<dyn protobuf::MessageDyn> {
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
    p
}

fn celcxx_order() -> Vec<u8> {
    let addr = encode_address("123 Main St", "San Francisco", "94105");
    let buyer = encode_person("Alice", 30, Some(&addr), 1, &["rust", "cel", "proto"], true);
    let item1 = encode_item("Widget", 500);
    let item2 = encode_item("Gadget", 2000);
    let item3 = encode_item("Thingamajig", 5000);
    encode_order(
        Some(&buyer),
        &[&item1, &item2, &item3],
        &[("priority", "high"), ("region", "us-west")],
    )
}

// ════════════════════════════════════════════════════════════
// GROUP 1: Steady-state hot path (env cached, program cached)
//
// This is the per-request cost in production:
//   bind protobuf bytes → evaluate cached program → extract result
// ════════════════════════════════════════════════════════════

fn bench_hot_path_simple(c: &mut Criterion) {
    let mut group = c.benchmark_group("hot_path/simple_field");
    let expr = "msg.name";

    // cel-cxx: env + program pre-built (cached)
    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let program = cel_cxx_runner::compile_only(&env, expr).unwrap();
    let bytes = celcxx_simple("Alice", 42);

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                .unwrap();
            program.evaluate(&activation).unwrap()
        });
    });

    // rscel: CelContext with program pre-compiled (cached)
    let mut ctx = rscel_runner::compile_only(expr).unwrap();
    group.bench_function("rscel", |b| {
        b.iter(|| {
            let mut bind_ctx = rscel::BindContext::new();
            bind_ctx.bind_param_proto_msg("msg", rscel_simple("Alice", 42));
            ctx.exec("main", &bind_ctx).unwrap()
        });
    });

    group.finish();
}

fn bench_hot_path_boolean(c: &mut Criterion) {
    let mut group = c.benchmark_group("hot_path/boolean_expr");
    let expr = "msg.id > 10 && msg.name == 'Alice'";

    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let program = cel_cxx_runner::compile_only(&env, expr).unwrap();
    let bytes = celcxx_simple("Alice", 42);

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                .unwrap();
            program.evaluate(&activation).unwrap()
        });
    });

    let mut ctx = rscel_runner::compile_only(expr).unwrap();
    group.bench_function("rscel", |b| {
        b.iter(|| {
            let mut bind_ctx = rscel::BindContext::new();
            bind_ctx.bind_param_proto_msg("msg", rscel_simple("Alice", 42));
            ctx.exec("main", &bind_ctx).unwrap()
        });
    });

    group.finish();
}

fn bench_hot_path_nested(c: &mut Criterion) {
    let mut group = c.benchmark_group("hot_path/nested_field");
    let expr = "person.address.city";

    let env = cel_cxx_runner::build_env(&[("person", "test.Person")]).unwrap();
    let program = cel_cxx_runner::compile_only(&env, expr).unwrap();
    let bytes = celcxx_person();

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("person", "test.Person", &bytes)
                .unwrap();
            program.evaluate(&activation).unwrap()
        });
    });

    let mut ctx = rscel_runner::compile_only(expr).unwrap();
    group.bench_function("rscel", |b| {
        b.iter(|| {
            let mut bind_ctx = rscel::BindContext::new();
            bind_ctx.bind_param_proto_msg("person", rscel_person());
            ctx.exec("main", &bind_ctx).unwrap()
        });
    });

    group.finish();
}

fn bench_hot_path_complex(c: &mut Criterion) {
    let mut group = c.benchmark_group("hot_path/complex_expr");
    let expr = "msg.id > 10 && msg.name.startsWith('A') && msg.id * 2 < 100";

    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let program = cel_cxx_runner::compile_only(&env, expr).unwrap();
    let bytes = celcxx_simple("Alice", 42);

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                .unwrap();
            program.evaluate(&activation).unwrap()
        });
    });

    let mut ctx = rscel_runner::compile_only(expr).unwrap();
    group.bench_function("rscel", |b| {
        b.iter(|| {
            let mut bind_ctx = rscel::BindContext::new();
            bind_ctx.bind_param_proto_msg("msg", rscel_simple("Alice", 42));
            ctx.exec("main", &bind_ctx).unwrap()
        });
    });

    group.finish();
}

// ════════════════════════════════════════════════════════════
// GROUP 2: Full round-trip with protobuf output extraction
//
// The real end-to-end: protobuf bytes in → CEL eval → protobuf bytes out
// (cel-cxx only — rscel can't extract protobuf bytes from results)
// ════════════════════════════════════════════════════════════

fn bench_protobuf_round_trip(c: &mut Criterion) {
    let mut group = c.benchmark_group("round_trip/proto_in_out");

    // Return a whole message, then extract its bytes
    let expr = "msg";
    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let program = cel_cxx_runner::compile_only(&env, expr).unwrap();
    let bytes = celcxx_simple("Alice", 42);

    group.bench_function("cel-cxx/eval+extract_bytes", |b| {
        b.iter(|| {
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                .unwrap();
            let result = program.evaluate(&activation).unwrap();
            let (_type_name, _out_bytes) = result.as_protobuf_bytes().unwrap();
        });
    });

    // Compare: eval returning a bool (no extraction needed)
    let bool_expr = "msg.id > 10";
    let bool_program = cel_cxx_runner::compile_only(&env, bool_expr).unwrap();

    group.bench_function("cel-cxx/eval_bool_only", |b| {
        b.iter(|| {
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                .unwrap();
            bool_program.evaluate(&activation).unwrap()
        });
    });

    group.finish();
}

// ════════════════════════════════════════════════════════════
// GROUP 3: Comprehensions on protobuf repeated fields
//
// cel-cxx only — rscel panics on repeated fields
// ════════════════════════════════════════════════════════════

fn bench_comprehension(c: &mut Criterion) {
    let mut group = c.benchmark_group("comprehension");
    let order_bytes = celcxx_order();

    let env = cel_cxx_runner::build_env(&[("order", "test.Order")]).unwrap();

    let exprs = [
        ("exists", "order.items.exists(i, i.price > 3000)"),
        ("filter_size", "order.items.filter(i, i.price > 1000).size()"),
        ("all", "order.items.all(i, i.price > 0)"),
        ("map_size", "order.items.map(i, i.name).size()"),
    ];

    for (label, expr) in &exprs {
        let program = cel_cxx_runner::compile_only(&env, expr).unwrap();
        group.bench_function(BenchmarkId::new("cel-cxx", *label), |b| {
            b.iter(|| {
                let activation = cel_cxx::Activation::new()
                    .bind_protobuf_variable("order", "test.Order", &order_bytes)
                    .unwrap();
                program.evaluate(&activation).unwrap()
            });
        });
    }

    group.finish();
}

// ════════════════════════════════════════════════════════════
// GROUP 4: Throughput — varying inputs, cached program
//
// Server pattern: same policy expression, 10k different requests
// ════════════════════════════════════════════════════════════

fn bench_throughput_varying_input(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput/10k_requests");
    let expr = "msg.id > 50";

    // Pre-encode 10k different protobuf messages
    let cxx_inputs: Vec<Vec<u8>> = (0..10_000)
        .map(|i| celcxx_simple(&format!("user_{i}"), i))
        .collect();

    // cel-cxx: cached env + cached program
    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let program = cel_cxx_runner::compile_only(&env, expr).unwrap();

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            for bytes in &cxx_inputs {
                let activation = cel_cxx::Activation::new()
                    .bind_protobuf_variable("msg", "test.SimpleMessage", bytes)
                    .unwrap();
                let _ = program.evaluate(&activation).unwrap();
            }
        });
    });

    // rscel: cached CelContext
    let mut ctx = rscel_runner::compile_only(expr).unwrap();
    group.bench_function("rscel", |b| {
        b.iter(|| {
            for i in 0..10_000i32 {
                let mut bind_ctx = rscel::BindContext::new();
                bind_ctx.bind_param_proto_msg("msg", rscel_simple(&format!("user_{i}"), i));
                let _ = ctx.exec("main", &bind_ctx).unwrap();
            }
        });
    });

    group.finish();
}

// ════════════════════════════════════════════════════════════
// GROUP 5: Multi-expression pipeline — cached expression pool
//
// Scenario: a request hits 5 different policy rules (all cached),
// evaluated against the same protobuf input
// ════════════════════════════════════════════════════════════

fn bench_multi_expr_pipeline(c: &mut Criterion) {
    let mut group = c.benchmark_group("pipeline/5_rules");

    let rules = [
        "msg.id > 0",
        "msg.name != ''",
        "msg.id < 10000",
        "msg.name.size() < 256",
        "msg.id > 10 && msg.name.startsWith('A')",
    ];

    // cel-cxx: shared env, 5 cached programs
    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let programs: Vec<_> = rules
        .iter()
        .map(|expr| cel_cxx_runner::compile_only(&env, expr).unwrap())
        .collect();
    let bytes = celcxx_simple("Alice", 42);

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            for program in &programs {
                let activation = cel_cxx::Activation::new()
                    .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                    .unwrap();
                let _ = program.evaluate(&activation).unwrap();
            }
        });
    });

    // rscel: CelContext with all 5 programs pre-compiled
    let mut ctx = rscel::CelContext::new();
    for (i, expr) in rules.iter().enumerate() {
        ctx.add_program_str(&format!("rule_{i}"), expr).unwrap();
    }

    group.bench_function("rscel", |b| {
        b.iter(|| {
            let mut bind_ctx = rscel::BindContext::new();
            bind_ctx.bind_param_proto_msg("msg", rscel_simple("Alice", 42));
            for i in 0..rules.len() {
                let _ = ctx.exec(&format!("rule_{i}"), &bind_ctx).unwrap();
            }
        });
    });

    group.finish();
}

// ════════════════════════════════════════════════════════════
// GROUP 6: Cache miss — first compile + eval (amortization baseline)
//
// How much does a cache miss cost? Compare to steady-state.
// ════════════════════════════════════════════════════════════

fn bench_cache_miss(c: &mut Criterion) {
    let mut group = c.benchmark_group("cache_miss/compile_and_eval");
    let expr = "msg.id > 10 && msg.name == 'Alice'";

    // cel-cxx: env cached, but expression is new (compile + eval)
    let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();
    let bytes = celcxx_simple("Alice", 42);

    group.bench_function("cel-cxx", |b| {
        b.iter(|| {
            let program = env.compile(expr).unwrap();
            let activation = cel_cxx::Activation::new()
                .bind_protobuf_variable("msg", "test.SimpleMessage", &bytes)
                .unwrap();
            program.evaluate(&activation).unwrap()
        });
    });

    // rscel: compile + eval
    group.bench_function("rscel", |b| {
        b.iter(|| {
            let mut ctx = rscel::CelContext::new();
            let mut bind_ctx = rscel::BindContext::new();
            bind_ctx.bind_param_proto_msg("msg", rscel_simple("Alice", 42));
            ctx.add_program_str("main", expr).unwrap();
            ctx.exec("main", &bind_ctx).unwrap()
        });
    });

    group.finish();
}

// ════════════════════════════════════════════════════════════
// GROUP 7: Amortization — how many evals until compile cost vanishes?
//
// Measure cache-miss + N cache-hits together
// ════════════════════════════════════════════════════════════

fn bench_amortization(c: &mut Criterion) {
    let mut group = c.benchmark_group("amortization");
    let expr = "msg.id > 10 && msg.name == 'Alice'";

    for n in [1, 10, 100, 1000] {
        // cel-cxx: compile once, eval N times
        let env = cel_cxx_runner::build_env(&[("msg", "test.SimpleMessage")]).unwrap();

        group.bench_function(BenchmarkId::new("cel-cxx", format!("compile+{n}_evals")), |b| {
            let inputs: Vec<Vec<u8>> = (0..n).map(|i| celcxx_simple("Alice", i)).collect();
            b.iter(|| {
                let program = env.compile(expr).unwrap();
                for bytes in &inputs {
                    let activation = cel_cxx::Activation::new()
                        .bind_protobuf_variable("msg", "test.SimpleMessage", bytes)
                        .unwrap();
                    let _ = program.evaluate(&activation).unwrap();
                }
            });
        });

        // rscel: compile once, eval N times
        group.bench_function(BenchmarkId::new("rscel", format!("compile+{n}_evals")), |b| {
            b.iter(|| {
                let mut ctx = rscel::CelContext::new();
                ctx.add_program_str("main", expr).unwrap();
                for i in 0..n {
                    let mut bind_ctx = rscel::BindContext::new();
                    bind_ctx.bind_param_proto_msg("msg", rscel_simple("Alice", i));
                    let _ = ctx.exec("main", &bind_ctx).unwrap();
                }
            });
        });
    }

    group.finish();
}

// ──────────────────────────────────────────────
// Registration
// ──────────────────────────────────────────────

criterion_group!(
    benches,
    bench_hot_path_simple,
    bench_hot_path_boolean,
    bench_hot_path_nested,
    bench_hot_path_complex,
    bench_protobuf_round_trip,
    bench_comprehension,
    bench_throughput_varying_input,
    bench_multi_expr_pipeline,
    bench_cache_miss,
    bench_amortization,
);
criterion_main!(benches);
