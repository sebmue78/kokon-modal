//! Fork: a ComfyUI INT8 checkpoint into a GGUF by hand, as the installer does after Moss-Frame's download:
//!   cargo run --release -p qls-core --example int8_gguf -- <in.safetensors> <out.gguf>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 {
        eprintln!("usage: int8_gguf <in.safetensors> <out.gguf>");
        std::process::exit(2);
    }
    match qls_core::int8_gguf::convert(a[1].as_ref(), a[2].as_ref()) {
        Ok(s) => println!("{} weights to Q8_0, {} tensors copied, {} bytes", s.quantized, s.copied, s.bytes),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
