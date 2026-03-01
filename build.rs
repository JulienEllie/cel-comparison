use std::env;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Generate prost types (for cel-cxx bytes-based binding)
    let prost_out = out_dir.join("prost");
    std::fs::create_dir_all(&prost_out).expect("Failed to create prost output dir");
    prost_build::Config::new()
        .out_dir(&prost_out)
        .compile_protos(&["proto/test.proto"], &["proto/"])
        .expect("Failed to compile proto with prost");

    // Generate protobuf-rs types (for rscel MessageDyn-based binding)
    protobuf_codegen::Codegen::new()
        .protoc()
        .include("proto")
        .inputs(["proto/test.proto"])
        .cargo_out_dir("protobuf_rs")
        .run_from_script();
}
