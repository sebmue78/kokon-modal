//! Fork: tries `imaging::keep_unchanged` on an edit's result and its original (both files):
//!   cargo run --release -p qls-core --example keep_unchanged -- <result.png> <original> <out.png>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let load = |p: &str| qls_core::imaging::decode_image(&std::fs::read(p).unwrap()).unwrap().pixels;
    let mut result = load(&a[1]);
    let original = load(&a[2]);
    let original = qls_core::imaging::resize(&original, result.width(), result.height());
    let t = std::time::Instant::now();
    let k = qls_core::imaging::keep_unchanged(&mut result, &original);
    println!("{k:?} in {:?}", t.elapsed());
    result.save(&a[3]).unwrap();
}
