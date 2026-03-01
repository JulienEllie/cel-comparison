use protobuf::MessageDyn;
use rscel::{BindContext, CelContext, CelValue};

use crate::CmpValue;

/// Convert an rscel CelValue to our normalized CmpValue.
fn celvalue_to_cmp(value: &CelValue) -> CmpValue {
    match value {
        CelValue::Bool(b) => CmpValue::Bool(*b),
        CelValue::Int(i) => CmpValue::Int(*i),
        CelValue::UInt(u) => CmpValue::Uint(*u),
        CelValue::Float(d) => CmpValue::Double(*d),
        CelValue::String(s) => CmpValue::String(s.clone()),
        CelValue::Bytes(b) => CmpValue::Bytes(b.clone().into_vec()),
        CelValue::Null => CmpValue::Null,
        CelValue::List(l) => CmpValue::List(l.iter().map(celvalue_to_cmp).collect()),
        CelValue::Err(e) => CmpValue::Error(format!("{e:?}")),
        other => CmpValue::Other(format!("{other:?}")),
    }
}

/// A protobuf variable for rscel: (name, boxed dynamic message).
pub struct RscelProtoVar {
    pub name: String,
    pub msg: Box<dyn MessageDyn>,
}

/// Compile and evaluate a CEL expression with protobuf variable bindings.
/// Catches panics (rscel panics on unsupported protobuf field types like repeated/map).
pub fn compile_and_eval(
    expr: &str,
    vars: Vec<RscelProtoVar>,
) -> std::result::Result<CmpValue, String> {
    let expr = expr.to_string();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let mut ctx = CelContext::new();
        let mut bind_ctx = BindContext::new();

        for var in vars {
            bind_ctx.bind_param_proto_msg(&var.name, var.msg);
        }

        ctx.add_program_str("main", &expr)
            .map_err(|e| format!("compile: {e:?}"))?;

        let result = ctx
            .exec("main", &bind_ctx)
            .map_err(|e| format!("eval: {e:?}"))?;

        Ok(celvalue_to_cmp(&result))
    }))
    .unwrap_or_else(|e| {
        let msg = if let Some(s) = e.downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = e.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        Err(format!("panic: {msg}"))
    })
}

/// Compile-only (for benchmarking compile time separately).
pub fn compile_only(expr: &str) -> std::result::Result<CelContext, String> {
    let mut ctx = CelContext::new();
    ctx.add_program_str("main", expr)
        .map_err(|e| format!("compile: {e:?}"))?;
    Ok(ctx)
}

/// Evaluate a pre-compiled program (for benchmarking eval time separately).
pub fn eval_only(
    ctx: &mut CelContext,
    vars: Vec<RscelProtoVar>,
) -> std::result::Result<CmpValue, String> {
    let mut bind_ctx = BindContext::new();
    for var in vars {
        bind_ctx.bind_param_proto_msg(&var.name, var.msg);
    }
    let result = ctx
        .exec("main", &bind_ctx)
        .map_err(|e| format!("eval: {e:?}"))?;
    Ok(celvalue_to_cmp(&result))
}
