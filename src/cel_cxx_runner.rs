use cel_cxx::*;

use crate::{CEL_CXX_DESCRIPTORS, CmpValue};

/// Convert a cel-cxx Value to our normalized CmpValue.
fn value_to_cmp(value: &Value) -> CmpValue {
    match value {
        Value::Bool(b) => CmpValue::Bool(*b),
        Value::Int(i) => CmpValue::Int(*i),
        Value::Uint(u) => CmpValue::Uint(*u),
        Value::Double(d) => CmpValue::Double(*d),
        Value::String(s) => CmpValue::String(s.to_string()),
        Value::Bytes(b) => CmpValue::Bytes(b.to_vec()),
        Value::Null => CmpValue::Null,
        Value::List(l) => CmpValue::List(l.iter().map(value_to_cmp).collect()),
        _ => CmpValue::Other(format!("{value:?}")),
    }
}

/// A protobuf variable (borrowed, for benchmarks).
pub struct ProtoVar<'a> {
    pub name: &'a str,
    pub type_name: &'a str,
    pub bytes: &'a [u8],
}

/// An owned protobuf variable (for tests where temporaries are involved).
pub struct OwnedProtoVar {
    pub name: String,
    pub type_name: String,
    pub bytes: Vec<u8>,
}

/// Build an environment with the shared descriptor set and declared protobuf variables.
pub fn build_env(var_decls: &[(&str, &str)]) -> Result<Env<'static, (), ()>, String> {
    let mut builder = Env::builder().with_file_descriptor_set(&CEL_CXX_DESCRIPTORS);

    for &(name, type_name) in var_decls {
        builder = builder
            .declare_protobuf_variable(name, type_name)
            .map_err(|e| format!("declare {name}: {e}"))?;
    }

    builder.build().map_err(|e| format!("build env: {e}"))
}

/// Compile and evaluate a CEL expression with protobuf variable bindings.
pub fn compile_and_eval(expr: &str, vars: &[ProtoVar]) -> Result<CmpValue, String> {
    let decls: Vec<(&str, &str)> = vars.iter().map(|v| (v.name, v.type_name)).collect();
    let env = build_env(&decls)?;

    let program = env.compile(expr).map_err(|e| format!("compile: {e}"))?;

    let mut activation = Activation::new();
    for var in vars {
        activation = activation
            .bind_protobuf_variable(var.name, var.type_name, var.bytes)
            .map_err(|e| format!("bind {}: {e}", var.name))?;
    }

    let result = program
        .evaluate(&activation)
        .map_err(|e| format!("eval: {e}"))?;
    Ok(value_to_cmp(&result))
}

/// Compile and evaluate with owned variables (convenient for tests).
pub fn compile_and_eval_owned(expr: &str, vars: &[OwnedProtoVar]) -> Result<CmpValue, String> {
    let decls: Vec<(&str, &str)> = vars
        .iter()
        .map(|v| (v.name.as_str(), v.type_name.as_str()))
        .collect();
    let env = build_env(&decls)?;

    let program = env.compile(expr).map_err(|e| format!("compile: {e}"))?;

    let mut activation = Activation::new();
    for var in vars {
        activation = activation
            .bind_protobuf_variable(&var.name, &var.type_name, &var.bytes)
            .map_err(|e| format!("bind {}: {e}", var.name))?;
    }

    let result = program
        .evaluate(&activation)
        .map_err(|e| format!("eval: {e}"))?;
    Ok(value_to_cmp(&result))
}

/// Compile-only (for benchmarking compile time separately).
pub fn compile_only(
    env: &Env<'static, (), ()>,
    expr: &str,
) -> Result<Program<'static, (), ()>, String> {
    env.compile(expr).map_err(|e| format!("compile: {e}"))
}

/// Evaluate a pre-compiled program (for benchmarking eval time separately).
pub fn eval_only(
    program: &Program<'static, (), ()>,
    vars: &[ProtoVar],
) -> Result<CmpValue, String> {
    let mut activation = Activation::new();
    for var in vars {
        activation = activation
            .bind_protobuf_variable(var.name, var.type_name, var.bytes)
            .map_err(|e| format!("bind {}: {e}", var.name))?;
    }
    let result = program
        .evaluate(&activation)
        .map_err(|e| format!("eval: {e}"))?;
    Ok(value_to_cmp(&result))
}
