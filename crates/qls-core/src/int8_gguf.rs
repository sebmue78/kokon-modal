//! Fork: a ComfyUI INT8 checkpoint (`int8_tensorwise`, with or without convrot) turned into a GGUF
//! once after its download (Moss-Frame, `catalog::MOSS_FRAME`). The engine runs such files directly,
//! but its INT8 path crashed at 1536 px on an RTX 3090 and needs 13-19 GB of VRAM; the GGUF runs at
//! 1536 and 2048 px in about 7.6 GB with the same images (moss-frame-q8 test, 2026-12-05).
//!
//! Every INT8 weight becomes Q8_0: dequantized as the engine's own INT8 path does
//! (`ggml_ext_get_rows_i8` in src/core/ggml_extend.cpp: int8 times its row scale over sqrt(group),
//! then the regular Hadamard rotation per group of input features), then quantized per block of 32
//! as ggml's `quantize_row_q8_0_ref`. Every other tensor is copied as it is (BF16, F16, F32). Tensor
//! names stay the checkpoint's, as `sd-cli -M convert -m` writes them.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const GGUF_ALIGN: u64 = 32;
const QK8_0: usize = 32;

/// ggml type ids.
const GGML_F32: u32 = 0;
const GGML_F16: u32 = 1;
const GGML_Q8_0: u32 = 8;
const GGML_BF16: u32 = 30;

/// What a conversion did, for the log.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub quantized: usize,
    pub copied: usize,
    pub bytes: u64,
}

struct Entry {
    dtype: String,
    shape: Vec<u64>,
    begin: u64,
    end: u64,
}

struct Out {
    name: String,
    ggml_type: u32,
    /// ggml order: `ne[0]` is the last (fastest) dimension of the safetensors shape.
    ne: Vec<u64>,
    size: u64,
    /// The INT8 group size (0: no rotation), for a weight that is converted.
    int8: Option<usize>,
}

fn invalid(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.into())
}

/// Turns the INT8 safetensors file `src` into a GGUF at `dst` (written in full; the caller renames it).
pub fn convert(src: &Path, dst: &Path) -> std::io::Result<Stats> {
    let mut f = File::open(src)?;
    let mut len = [0u8; 8];
    f.read_exact(&mut len)?;
    let hlen = u64::from_le_bytes(len);
    if hlen > 64 << 20 {
        return Err(invalid("safetensors header too large"));
    }
    let mut hbuf = vec![0u8; hlen as usize];
    f.read_exact(&mut hbuf)?;
    let header: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&hbuf).map_err(|e| invalid(format!("safetensors header: {e}")))?;
    let data_start = 8 + hlen;
    let file_len = f.metadata()?.len();

    let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
    for (name, v) in &header {
        if name == "__metadata__" {
            continue;
        }
        let dtype = v["dtype"].as_str().ok_or_else(|| invalid(format!("{name}: no dtype")))?.to_string();
        let shape: Vec<u64> = v["shape"].as_array().ok_or_else(|| invalid(format!("{name}: no shape")))?.iter().map(|d| d.as_u64().unwrap_or(0)).collect();
        let off = v["data_offsets"].as_array().ok_or_else(|| invalid(format!("{name}: no offsets")))?;
        let (begin, end) = (off[0].as_u64().unwrap_or(u64::MAX), off[1].as_u64().unwrap_or(0));
        if begin > end || data_start + end > file_len {
            return Err(invalid(format!("{name}: data out of bounds")));
        }
        entries.insert(name.clone(), Entry { dtype, shape, begin: data_start + begin, end: data_start + end });
    }
    let read = |f: &mut File, e: &Entry| -> std::io::Result<Vec<u8>> {
        let mut b = vec![0u8; (e.end - e.begin) as usize];
        f.seek(SeekFrom::Start(e.begin))?;
        f.read_exact(&mut b)?;
        Ok(b)
    };

    // The modules ComfyUI quantized: `<module>.comfy_quant` holds their JSON config.
    let mut groups: HashMap<String, usize> = HashMap::new();
    for (name, e) in &entries {
        if let Some(module) = name.strip_suffix(".comfy_quant") {
            let cfg: serde_json::Value = serde_json::from_slice(&read(&mut f, e)?).map_err(|e| invalid(format!("{name}: {e}")))?;
            let format = cfg["format"].as_str().unwrap_or("");
            if format != "int8_tensorwise" {
                return Err(invalid(format!("{module}: quantization {format:?} is not supported")));
            }
            let group = if cfg["convrot"].as_bool().unwrap_or(false) { cfg["convrot_groupsize"].as_u64().unwrap_or(256) as usize } else { 0 };
            if group > 0 && (group > 256 || !is_power_of_4(group)) {
                return Err(invalid(format!("{module}: convrot group {group}")));
            }
            groups.insert(module.to_string(), group);
        }
    }

    let mut outs = Vec::new();
    for (name, e) in &entries {
        let module = name.rsplit_once('.').map(|(m, _)| m).unwrap_or("");
        let quantized_module = groups.contains_key(module);
        if name.ends_with(".comfy_quant") || (quantized_module && (name.ends_with(".weight_scale") || name.ends_with(".input_scale"))) {
            continue;
        }
        let ne: Vec<u64> = e.shape.iter().rev().copied().collect();
        let n: u64 = e.shape.iter().product();
        let out = if e.dtype == "I8" {
            let group = *groups.get(module).filter(|_| name.ends_with(".weight")).ok_or_else(|| invalid(format!("{name}: INT8 without its config")))?;
            if e.shape.len() != 2 || ne[0] as usize % QK8_0 != 0 || (group > 0 && ne[0] as usize % group != 0) {
                return Err(invalid(format!("{name}: shape {:?}", e.shape)));
            }
            Out { name: name.clone(), ggml_type: GGML_Q8_0, ne, size: n / QK8_0 as u64 * 34, int8: Some(group) }
        } else {
            let (t, width) = match e.dtype.as_str() {
                "F32" => (GGML_F32, 4),
                "F16" => (GGML_F16, 2),
                "BF16" => (GGML_BF16, 2),
                other => return Err(invalid(format!("{name}: dtype {other} is not supported"))),
            };
            if n * width != e.end - e.begin {
                return Err(invalid(format!("{name}: size does not match its shape")));
            }
            Out { name: name.clone(), ggml_type: t, ne, size: n * width, int8: None }
        };
        outs.push(out);
    }

    let mut w = BufWriter::with_capacity(8 << 20, File::create(dst)?);
    w.write_all(b"GGUF")?;
    w.write_all(&3u32.to_le_bytes())?;
    w.write_all(&(outs.len() as u64).to_le_bytes())?;
    w.write_all(&0u64.to_le_bytes())?;
    let mut meta = 24u64;
    let mut offset = 0u64;
    let mut offsets = Vec::with_capacity(outs.len());
    for o in &outs {
        w.write_all(&(o.name.len() as u64).to_le_bytes())?;
        w.write_all(o.name.as_bytes())?;
        w.write_all(&(o.ne.len() as u32).to_le_bytes())?;
        for d in &o.ne {
            w.write_all(&d.to_le_bytes())?;
        }
        w.write_all(&o.ggml_type.to_le_bytes())?;
        w.write_all(&offset.to_le_bytes())?;
        meta += 8 + o.name.len() as u64 + 4 + 8 * o.ne.len() as u64 + 4 + 8;
        offsets.push(offset);
        offset = align(offset + o.size);
    }
    let mut pos = 0u64;
    pad(&mut w, align(meta) - meta)?;
    let mut stats = Stats::default();
    for (o, at) in outs.iter().zip(offsets) {
        pad(&mut w, at - pos)?;
        let e = &entries[&o.name];
        let bytes = match o.int8 {
            Some(group) => {
                let module = o.name.rsplit_once('.').map(|(m, _)| m).unwrap_or("");
                let scale_entry = entries.get(&format!("{module}.weight_scale")).ok_or_else(|| invalid(format!("{module}: no weight_scale")))?;
                if scale_entry.dtype != "F32" {
                    return Err(invalid(format!("{module}: weight_scale is {}", scale_entry.dtype)));
                }
                let scales: Vec<f32> = read(&mut f, scale_entry)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                let (k, rows) = (o.ne[0] as usize, o.ne[1] as usize);
                if scales.len() != 1 && scales.len() != rows {
                    return Err(invalid(format!("{module}: {} scales for {rows} rows", scales.len())));
                }
                let q = read(&mut f, e)?;
                stats.quantized += 1;
                quantize_int8_rows(&q, &scales, k, group)
            }
            None => {
                stats.copied += 1;
                read(&mut f, e)?
            }
        };
        debug_assert_eq!(bytes.len() as u64, o.size);
        w.write_all(&bytes)?;
        pos = at + o.size;
    }
    w.flush()?;
    stats.bytes = w.get_ref().metadata()?.len();
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(stats)
}

fn is_power_of_4(mut g: usize) -> bool {
    while g > 1 && g % 4 == 0 {
        g /= 4;
    }
    g == 1
}

fn align(n: u64) -> u64 {
    n.div_ceil(GGUF_ALIGN) * GGUF_ALIGN
}

fn pad(w: &mut impl Write, n: u64) -> std::io::Result<()> {
    w.write_all(&vec![0u8; n as usize])
}

/// The engine's INT8 rows (`k` int8 per row, a scale per row or one for all) as Q8_0 blocks.
fn quantize_int8_rows(q: &[u8], scales: &[f32], k: usize, group: usize) -> Vec<u8> {
    let rows = q.len() / k;
    let norm = if group > 0 { 1.0 / (group as f32).sqrt() } else { 1.0 };
    let mut out = Vec::with_capacity(rows * k / QK8_0 * 34);
    let mut row = vec![0f32; k];
    for r in 0..rows {
        let s = scales[if scales.len() == 1 { 0 } else { r }] * norm;
        for (x, &b) in row.iter_mut().zip(&q[r * k..(r + 1) * k]) {
            *x = (b as i8) as f32 * s;
        }
        if group > 0 {
            hadamard(&mut row, group);
        }
        quantize_q8_0(&row, &mut out);
    }
    out
}

/// The regular Hadamard rotation of `ggml_ext_get_rows_i8`, in place, per group of `group` values.
pub(crate) fn hadamard(v: &mut [f32], group: usize) {
    let mut stride = 1;
    while stride < group {
        let mut base = 0;
        while base < v.len() {
            for j in 0..stride {
                let i = base + j;
                let (a, b, c, d) = (v[i], v[i + stride], v[i + 2 * stride], v[i + 3 * stride]);
                v[i] = a + b + c - d;
                v[i + stride] = a + b - c + d;
                v[i + 2 * stride] = a - b + c + d;
                v[i + 3 * stride] = -a + b + c + d;
            }
            base += 4 * stride;
        }
        stride *= 4;
    }
}

/// ggml's `quantize_row_q8_0_ref`: per block of 32, an f16 scale and 32 int8.
fn quantize_q8_0(x: &[f32], out: &mut Vec<u8>) {
    for block in x.chunks_exact(QK8_0) {
        let amax = block.iter().fold(0f32, |m, v| m.max(v.abs()));
        let d = amax / 127.0;
        let id = if d != 0.0 { 1.0 / d } else { 0.0 };
        out.extend_from_slice(&half::f16::from_f32(d).to_le_bytes());
        out.extend(block.iter().map(|v| ((v * id).round() as i8) as u8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st_file(path: &Path, tensors: &[(&str, &str, Vec<u64>, Vec<u8>)]) {
        let mut header = serde_json::Map::new();
        let mut data = Vec::new();
        for (name, dtype, shape, bytes) in tensors {
            header.insert(name.to_string(), serde_json::json!({"dtype": dtype, "shape": shape, "data_offsets": [data.len(), data.len() + bytes.len()]}));
            data.extend_from_slice(bytes);
        }
        let h = serde_json::to_vec(&header).unwrap();
        let mut f = File::create(path).unwrap();
        f.write_all(&(h.len() as u64).to_le_bytes()).unwrap();
        f.write_all(&h).unwrap();
        f.write_all(&data).unwrap();
    }

    /// Reads back a GGUF written above: name -> (type, ne, data).
    fn read_gguf(path: &Path) -> HashMap<String, (u32, Vec<u64>, Vec<u8>)> {
        let b = std::fs::read(path).unwrap();
        assert_eq!(&b[..4], b"GGUF");
        let u32_at = |p: usize| u32::from_le_bytes(b[p..p + 4].try_into().unwrap());
        let u64_at = |p: usize| u64::from_le_bytes(b[p..p + 8].try_into().unwrap());
        assert_eq!(u32_at(4), 3);
        let n = u64_at(8) as usize;
        assert_eq!(u64_at(16), 0);
        let mut p = 24;
        let mut infos = Vec::new();
        for _ in 0..n {
            let l = u64_at(p) as usize;
            let name = String::from_utf8(b[p + 8..p + 8 + l].to_vec()).unwrap();
            p += 8 + l;
            let dims = u32_at(p) as usize;
            let ne: Vec<u64> = (0..dims).map(|i| u64_at(p + 4 + 8 * i)).collect();
            p += 4 + 8 * dims;
            let t = u32_at(p);
            let off = u64_at(p + 4);
            p += 12;
            infos.push((name, t, ne, off));
        }
        let start = align(p as u64) as usize;
        let mut out = HashMap::new();
        for (i, (name, t, ne, off)) in infos.iter().enumerate() {
            assert_eq!(off % GGUF_ALIGN, 0);
            let end = infos.get(i + 1).map(|x| start + x.3 as usize).unwrap_or(b.len());
            out.insert(name.clone(), (*t, ne.clone(), b[start + *off as usize..end].to_vec()));
        }
        out
    }

    fn dequant_q8_0(b: &[u8]) -> Vec<f32> {
        b.chunks_exact(34).flat_map(|c| {
            let d = half::f16::from_le_bytes([c[0], c[1]]).to_f32();
            c[2..].iter().map(move |&q| (q as i8) as f32 * d)
        }).collect()
    }

    #[test]
    fn hadamard_is_its_own_inverse_up_to_the_group_size() {
        let mut v: Vec<f32> = (0..512).map(|i| ((i * 37 % 101) as f32 - 50.0) / 7.0).collect();
        let orig = v.clone();
        hadamard(&mut v, 256);
        hadamard(&mut v, 256);
        for (a, b) in v.iter().zip(&orig) {
            assert!((a / 256.0 - b).abs() < 1e-3, "{a} {b}");
        }
    }

    #[test]
    fn converts_an_int8_convrot_checkpoint_to_q8_0() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        // A weight [rows=4, in=512] made the way ComfyUI does: rotated, scaled per row, rounded.
        let (rows, k, group) = (4usize, 512usize, 256usize);
        let w: Vec<f32> = (0..rows * k).map(|i| ((i * 7919 % 1013) as f32 - 506.0) / 300.0).collect();
        let mut q = Vec::new();
        let mut scales = Vec::new();
        for r in 0..rows {
            let mut row = w[r * k..(r + 1) * k].to_vec();
            hadamard(&mut row, group);
            row.iter_mut().for_each(|x| *x /= (group as f32).sqrt());
            let s = row.iter().fold(0f32, |m, v| m.max(v.abs())) / 127.0;
            scales.extend_from_slice(&s.to_le_bytes());
            q.extend(row.iter().map(|x| ((x / s).round() as i8) as u8));
        }
        let cfg = br#"{"format":"int8_tensorwise","convrot":true,"convrot_groupsize":256}"#.to_vec();
        let norm: Vec<u8> = [1.5f32, -2.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let bf: Vec<u8> = vec![0x80, 0x3f, 0x00, 0x40]; // BF16 1.0, 2.0
        let src = dir.join("m.safetensors");
        st_file(&src, &[
            ("layers.0.proj.weight", "I8", vec![rows as u64, k as u64], q),
            ("layers.0.proj.weight_scale", "F32", vec![rows as u64, 1], scales),
            ("layers.0.proj.comfy_quant", "U8", vec![cfg.len() as u64], cfg),
            ("layers.0.norm.weight", "F32", vec![2], norm.clone()),
            ("final.bias", "BF16", vec![2], bf.clone()),
        ]);
        let dst = dir.join("m.gguf");
        let stats = convert(&src, &dst).unwrap();
        assert_eq!((stats.quantized, stats.copied), (1, 2));
        let g = read_gguf(&dst);
        assert_eq!(g.len(), 3);
        let (t, ne, data) = &g["layers.0.proj.weight"];
        assert_eq!((*t, ne.clone()), (GGML_Q8_0, vec![k as u64, rows as u64]));
        let back = dequant_q8_0(&data[..rows * k / 32 * 34]);
        let amax = w.iter().fold(0f32, |m, v| m.max(v.abs()));
        let err = back.iter().zip(&w).fold(0f32, |m, (a, b)| m.max((a - b).abs())) / amax;
        assert!(err < 0.02, "relative error {err}");
        assert_eq!(g["layers.0.norm.weight"].0, GGML_F32);
        assert_eq!(&g["layers.0.norm.weight"].2[..8], &norm[..]);
        assert_eq!((g["final.bias"].0, &g["final.bias"].2[..4]), (GGML_BF16, &bf[..]));
    }

    #[test]
    fn refuses_other_quantizations_and_damaged_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let src = dir.join("w4.safetensors");
        let cfg = br#"{"format":"convrot_w4a4"}"#.to_vec();
        st_file(&src, &[("a.weight", "I8", vec![1, 32], vec![0; 32]), ("a.comfy_quant", "U8", vec![cfg.len() as u64], cfg)]);
        assert!(convert(&src, &dir.join("o.gguf")).is_err());
        std::fs::write(dir.join("cut.safetensors"), [200u8, 0, 0, 0, 0, 0, 0, 0, b'{']).unwrap();
        assert!(convert(&dir.join("cut.safetensors"), &dir.join("o.gguf")).is_err());
    }
}
