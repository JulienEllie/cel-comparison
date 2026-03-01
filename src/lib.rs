use std::sync::LazyLock;

pub mod cel_cxx_runner;
pub mod rscel_runner;

// prost-generated types (for cel-cxx encoding)
pub mod prost_proto {
    include!(concat!(env!("OUT_DIR"), "/prost/test.rs"));
}

// protobuf-rs generated types (for rscel MessageDyn binding)
pub mod pb_proto {
    include!(concat!(env!("OUT_DIR"), "/protobuf_rs/mod.rs"));
}

/// Pre-compiled FileDescriptorSet for cel-cxx (protox → prost encoding).
pub static CEL_CXX_DESCRIPTORS: LazyLock<Vec<u8>> = LazyLock::new(|| {
    use prost::Message;
    protox::compile(["proto/test.proto"], ["proto/"])
        .unwrap()
        .encode_to_vec()
});

/// Normalized comparison value extracted from either engine's result.
#[derive(Debug, Clone, PartialEq)]
pub enum CmpValue {
    Bool(bool),
    Int(i64),
    Uint(u64),
    Double(f64),
    String(String),
    Bytes(Vec<u8>),
    Null,
    List(Vec<CmpValue>),
    Error(String),
    /// Opaque — value exists but we can't normalize it further
    Other(String),
}

impl std::fmt::Display for CmpValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CmpValue::Bool(b) => write!(f, "{b}"),
            CmpValue::Int(i) => write!(f, "{i}"),
            CmpValue::Uint(u) => write!(f, "{u}u"),
            CmpValue::Double(d) => write!(f, "{d}"),
            CmpValue::String(s) => write!(f, "\"{s}\""),
            CmpValue::Bytes(b) => write!(f, "{b:?}"),
            CmpValue::Null => write!(f, "null"),
            CmpValue::List(l) => write!(f, "{l:?}"),
            CmpValue::Error(e) => write!(f, "error({e})"),
            CmpValue::Other(o) => write!(f, "other({o})"),
        }
    }
}

// ── Low-level protobuf encoding helpers (for cel-cxx bytes binding) ──

pub fn encode_string_field(buf: &mut Vec<u8>, field_number: u32, value: &str) {
    use prost::encoding::*;
    if !value.is_empty() {
        encode_key(field_number, WireType::LengthDelimited, buf);
        encode_varint(value.len() as u64, buf);
        buf.extend_from_slice(value.as_bytes());
    }
}

pub fn encode_varint_field(buf: &mut Vec<u8>, field_number: u32, value: i32) {
    use prost::encoding::*;
    if value != 0 {
        encode_key(field_number, WireType::Varint, buf);
        encode_varint(value as i64 as u64, buf);
    }
}

pub fn encode_bool_field(buf: &mut Vec<u8>, field_number: u32, value: bool) {
    use prost::encoding::*;
    if value {
        encode_key(field_number, WireType::Varint, buf);
        encode_varint(1, buf);
    }
}

pub fn encode_nested_field(buf: &mut Vec<u8>, field_number: u32, nested: &[u8]) {
    use prost::encoding::*;
    if !nested.is_empty() {
        encode_key(field_number, WireType::LengthDelimited, buf);
        encode_varint(nested.len() as u64, buf);
        buf.extend_from_slice(nested);
    }
}

pub fn encode_repeated_strings(buf: &mut Vec<u8>, field_number: u32, values: &[&str]) {
    use prost::encoding::*;
    for v in values {
        encode_key(field_number, WireType::LengthDelimited, buf);
        encode_varint(v.len() as u64, buf);
        buf.extend_from_slice(v.as_bytes());
    }
}

pub fn encode_map_string_string(buf: &mut Vec<u8>, field_number: u32, entries: &[(&str, &str)]) {
    use prost::encoding::*;
    for (key, value) in entries {
        let mut entry = Vec::new();
        encode_string_field(&mut entry, 1, key);
        encode_string_field(&mut entry, 2, value);
        encode_key(field_number, WireType::LengthDelimited, buf);
        encode_varint(entry.len() as u64, buf);
        buf.extend_from_slice(&entry);
    }
}

pub fn encode_varint_i64_field(buf: &mut Vec<u8>, field_number: u32, value: i64) {
    use prost::encoding::*;
    if value != 0 {
        encode_key(field_number, WireType::Varint, buf);
        #[allow(clippy::cast_sign_loss)]
        encode_varint(value as u64, buf);
    }
}

// ── Message-level encoding helpers ──

pub fn encode_simple_message(name: &str, id: i32) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_string_field(&mut buf, 1, name);
    encode_varint_field(&mut buf, 2, id);
    buf
}

pub fn encode_address(street: &str, city: &str, zip: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_string_field(&mut buf, 1, street);
    encode_string_field(&mut buf, 2, city);
    encode_string_field(&mut buf, 3, zip);
    buf
}

pub fn encode_person(
    name: &str,
    age: i32,
    address: Option<&[u8]>,
    status: i32,
    tags: &[&str],
    active: bool,
) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_string_field(&mut buf, 1, name);
    encode_varint_field(&mut buf, 2, age);
    if let Some(addr) = address {
        encode_nested_field(&mut buf, 3, addr);
    }
    encode_varint_field(&mut buf, 4, status);
    encode_repeated_strings(&mut buf, 5, tags);
    encode_bool_field(&mut buf, 6, active);
    buf
}

pub fn encode_item(name: &str, price: i32) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_string_field(&mut buf, 1, name);
    encode_varint_field(&mut buf, 2, price);
    buf
}

pub fn encode_order(buyer: Option<&[u8]>, items: &[&[u8]], labels: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(b) = buyer {
        encode_nested_field(&mut buf, 1, b);
    }
    for item in items {
        encode_nested_field(&mut buf, 2, item);
    }
    encode_map_string_string(&mut buf, 3, labels);
    buf
}

pub fn encode_duration(seconds: i64, nanos: i32) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_varint_i64_field(&mut buf, 1, seconds);
    encode_varint_field(&mut buf, 2, nanos);
    buf
}

pub fn encode_timestamp(seconds: i64, nanos: i32) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_varint_i64_field(&mut buf, 1, seconds);
    encode_varint_field(&mut buf, 2, nanos);
    buf
}

pub fn encode_int64_value(value: i64) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_varint_i64_field(&mut buf, 1, value);
    buf
}

pub fn encode_string_value(value: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_string_field(&mut buf, 1, value);
    buf
}

pub fn encode_bool_value(value: bool) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_bool_field(&mut buf, 1, value);
    buf
}

pub fn encode_struct_with_string_values(entries: &[(&str, &str)]) -> Vec<u8> {
    use prost::encoding::*;
    let mut buf = Vec::new();
    for (key, val) in entries {
        let mut value_msg = Vec::new();
        encode_string_field(&mut value_msg, 3, val);
        let mut entry = Vec::new();
        encode_string_field(&mut entry, 1, key);
        encode_nested_field(&mut entry, 2, &value_msg);
        encode_key(1, WireType::LengthDelimited, &mut buf);
        encode_varint(entry.len() as u64, &mut buf);
        buf.extend_from_slice(&entry);
    }
    buf
}

pub fn encode_event(
    name: &str,
    created_at: Option<&[u8]>,
    ttl: Option<&[u8]>,
    optional_count: Option<&[u8]>,
    optional_label: Option<&[u8]>,
    optional_flag: Option<&[u8]>,
    metadata: Option<&[u8]>,
) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_string_field(&mut buf, 1, name);
    if let Some(ts) = created_at {
        encode_nested_field(&mut buf, 2, ts);
    }
    if let Some(d) = ttl {
        encode_nested_field(&mut buf, 3, d);
    }
    if let Some(c) = optional_count {
        encode_nested_field(&mut buf, 4, c);
    }
    if let Some(l) = optional_label {
        encode_nested_field(&mut buf, 5, l);
    }
    if let Some(f) = optional_flag {
        encode_nested_field(&mut buf, 6, f);
    }
    if let Some(m) = metadata {
        encode_nested_field(&mut buf, 7, m);
    }
    buf
}
