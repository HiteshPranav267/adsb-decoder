//! Compiles the model to WebAssembly and writes it to ui/model.js as base64 text.
//! Base64 is used because browsers refuse to load a separate .wasm file when a page
//! is opened by double-clicking it (file://).
//! The recorded results of stages 5 and 6 go into the same file.
//! Run from the model/ folder: cargo run --bin build_ui

use std::{fs, process::Command};

const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Every 3 bytes (24 bits) become 4 characters of 6 bits each.
fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let n = (chunk[0] as u32) << 16 | (b1 as u32) << 8 | b2 as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('='); // padding when the last chunk is short
            }
        }
    }
    out
}

fn main() {
    let status = Command::new("cargo")
        .args(["build", "--release", "--lib", "--target", "wasm32-unknown-unknown"])
        .status()
        .expect("could not start cargo");
    assert!(status.success(), "WebAssembly build failed");

    let name = env!("CARGO_PKG_NAME").replace('-', "_");
    let wasm = fs::read(format!("target/wasm32-unknown-unknown/release/{name}.wasm"))
        .expect("wasm file not found, run this from the model/ folder");
    let results = fs::read_to_string("../results/detection.csv").expect("run the sweep first");
    let cosim = fs::read_to_string("../results/cosim.csv").expect("run tb/run.sh first");
    let mutants = fs::read_to_string("../results/mutants.txt").expect("run tb/mutants.sh first");
    // {:?} prints a string with quotes and \n escapes, which JavaScript reads the same way.
    let script = format!("const MODEL_WASM = \"{}\";\nconst DETECTION_CSV = {results:?};\n\
        const COSIM_CSV = {cosim:?};\nconst MUTANTS_TXT = {mutants:?};\n", base64(&wasm));
    fs::write("../ui/model.js", script)
        .expect("could not write ui/model.js");
    println!("wrote ui/model.js ({} bytes of wasm)", wasm.len());
}

#[cfg(test)]
mod tests {
    use super::base64;
    #[test]
    fn matches_rfc4648_examples() {
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"f"), "Zg==");
    }
}
