//! Fork: folds a LoRA into a Q8_0 GGUF for good, so the engine runs the model with it without
//! applying a LoRA. Needed for SenseNova U1.6: the engine (commit 1814814) loads it as a whole model
//! (`--model`, bare tensor names) but applies runtime LoRAs only to tensors named
//! `model.diffusion_model.*`, so its 8-step LoRA is skipped (measured on an RTX 3090, 2026-11-29: the
//! image with the LoRA equals the one without), and merging at load (`--lora-apply-mode
//! immediately`) aborts on the Q6_K/Q8_0 weights ("cannot run the operation (CPY)").
//!
//! The merged file has the same layout as the original (Q8_0 blocks stay Q8_0, same sizes), so the
//! original is copied and only the LoRA's tensors are rewritten in place:
//! `W += strength * alpha / rank * up @ down`, as SenseNova's own loader merges it
//! (`sensenova_u1.utils.lora.load_and_merge_lora_weight`).

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::error::{AppError, AppResult};

const GGML_TYPE_F32: u32 = 0;
const GGML_TYPE_Q8_0: u32 = 8;
const Q8_BLOCK: usize = 32;
const Q8_BLOCK_BYTES: usize = 34;

/// A tensor of a GGUF file: ggml type, dimensions in ggml order (`ne[0]` = values per row) and
/// absolute byte offset of its data.
#[derive(Debug, Clone)]
pub struct GgufTensor {
    pub ty: u32,
    pub ne: Vec<u64>,
    pub offset: u64,
}

struct Reader<R: Read> {
    r: R,
}

impl<R: Read> Reader<R> {
    fn bytes<const N: usize>(&mut self) -> std::io::Result<[u8; N]> {
        let mut b = [0u8; N];
        self.r.read_exact(&mut b)?;
        Ok(b)
    }
    fn u32(&mut self) -> std::io::Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn u64(&mut self) -> std::io::Result<u64> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
    fn string(&mut self) -> std::io::Result<String> {
        let n = self.u64()?;
        if n > 1 << 24 {
            return Err(bad("string too long"));
        }
        let mut b = vec![0u8; n as usize];
        self.r.read_exact(&mut b)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    /// Reads a value of GGUF type `ty`; returns it as u64 when it is an unsigned integer.
    fn value(&mut self, ty: u32) -> std::io::Result<Option<u64>> {
        let skip = |me: &mut Self, n: usize| -> std::io::Result<()> {
            let mut b = vec![0u8; n];
            me.r.read_exact(&mut b)
        };
        match ty {
            0 | 1 | 7 => skip(self, 1).map(|_| None),
            2 | 3 => skip(self, 2).map(|_| None),
            4 => self.u32().map(|v| Some(v as u64)),
            5 | 6 => skip(self, 4).map(|_| None),
            8 => self.string().map(|_| None),
            9 => {
                let et = self.u32()?;
                let n = self.u64()?;
                if n > 1 << 26 {
                    return Err(bad("array too long"));
                }
                for _ in 0..n {
                    self.value(et)?;
                }
                Ok(None)
            }
            10 => self.u64().map(Some),
            11 | 12 => skip(self, 8).map(|_| None),
            _ => Err(bad("unknown value type")),
        }
    }
}

fn bad(m: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, m)
}

/// The tensors of a GGUF file by name, with their absolute data offsets.
pub fn gguf_tensors(path: &Path) -> std::io::Result<HashMap<String, GgufTensor>> {
    let mut f = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut g = Reader { r: &mut f };
    if &g.bytes::<4>()? != b"GGUF" {
        return Err(bad("not a GGUF file"));
    }
    if g.u32()? < 2 {
        return Err(bad("GGUF version 1 is not supported"));
    }
    let (n_tensors, n_kv) = (g.u64()?, g.u64()?);
    if n_tensors > 100_000 || n_kv > 100_000 {
        return Err(bad("too many entries"));
    }
    let mut alignment = 32u64;
    for _ in 0..n_kv {
        let key = g.string()?;
        let ty = g.u32()?;
        let v = g.value(ty)?;
        if key == "general.alignment" {
            alignment = v.filter(|a| *a > 0).unwrap_or(32);
        }
    }
    let mut infos = Vec::with_capacity(n_tensors as usize);
    for _ in 0..n_tensors {
        let name = g.string()?;
        let nd = g.u32()?;
        if nd > 8 {
            return Err(bad("bad tensor dimensions"));
        }
        let ne = (0..nd).map(|_| g.u64()).collect::<std::io::Result<Vec<u64>>>()?;
        let ty = g.u32()?;
        let off = g.u64()?;
        infos.push((name, ty, ne, off));
    }
    let pos = f.stream_position()?;
    let data_start = pos.div_ceil(alignment) * alignment;
    Ok(infos.into_iter().map(|(name, ty, ne, off)| (name, GgufTensor { ty, ne, offset: data_start + off })).collect())
}

pub fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) as u32) << 31;
    let exp = ((h >> 10) & 0x1f) as u32;
    let man = (h & 0x3ff) as u32;
    let bits = match (exp, man) {
        (0, 0) => sign,
        (0, _) => {
            // Subnormal: normalize.
            let mut e = 113u32;
            let mut m = man;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x3ff) << 13)
        }
        (0x1f, 0) => sign | 0x7f80_0000,
        (0x1f, _) => sign | 0x7fc0_0000,
        _ => sign | ((exp + 112) << 23) | (man << 13),
    };
    f32::from_bits(bits)
}

/// f32 to IEEE half, rounding to nearest even (what ggml's `GGML_FP32_TO_FP16` does).
pub fn f32_to_f16(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32;
    let man = b & 0x7f_ffff;
    if exp == 0xff {
        return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = man | 0x80_0000;
        let shift = (14 - e) as u32;
        let half = 1u32 << (shift - 1);
        let rest = m & ((1u32 << shift) - 1);
        let mut v = m >> shift;
        if rest > half || (rest == half && v & 1 == 1) {
            v += 1;
        }
        return sign | v as u16;
    }
    let mut v = ((e as u32) << 10) | (man >> 13);
    let rest = man & 0x1fff;
    if rest > 0x1000 || (rest == 0x1000 && v & 1 == 1) {
        v += 1;
    }
    sign | v as u16
}

fn bf16_to_f32(b: [u8; 2]) -> f32 {
    f32::from_bits((u16::from_le_bytes(b) as u32) << 16)
}

/// The values of a safetensors tensor as f32 (BF16, F16 or F32).
fn st_values(file: &mut File, data_start: u64, t: &crate::lora::StTensor) -> AppResult<Vec<f32>> {
    let len = (t.end - t.start) as usize;
    let mut raw = vec![0u8; len];
    file.seek(SeekFrom::Start(data_start + t.start)).and_then(|_| file.read_exact(&mut raw)).map_err(|e| AppError::internal(format!("reading the LoRA: {e}")))?;
    Ok(match t.dtype.as_str() {
        "BF16" => raw.chunks_exact(2).map(|c| bf16_to_f32([c[0], c[1]])).collect(),
        "F16" => raw.chunks_exact(2).map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]]))).collect(),
        "F32" => raw.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
        d => return Err(AppError::invalid(format!("The LoRA has {d} weights; only BF16, F16 and F32 can be merged."))),
    })
}

/// One Q8_0 row (`n` values, a multiple of 32) to f32.
fn dequant_q8_0(row: &[u8], out: &mut [f32]) {
    for (b, o) in row.chunks_exact(Q8_BLOCK_BYTES).zip(out.chunks_exact_mut(Q8_BLOCK)) {
        let d = f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
        for (q, v) in b[2..].iter().zip(o.iter_mut()) {
            *v = (*q as i8) as f32 * d;
        }
    }
}

/// f32 to one Q8_0 row, as ggml's reference quantizer (`quantize_row_q8_0_ref`).
fn quant_q8_0(x: &[f32], row: &mut [u8]) {
    for (v, b) in x.chunks_exact(Q8_BLOCK).zip(row.chunks_exact_mut(Q8_BLOCK_BYTES)) {
        let amax = v.iter().fold(0f32, |m, x| m.max(x.abs()));
        let d = amax / 127.0;
        let id = if d != 0.0 { 1.0 / d } else { 0.0 };
        b[..2].copy_from_slice(&f32_to_f16(d).to_le_bytes());
        for (q, x) in b[2..].iter_mut().zip(v) {
            *q = ((x * id).round() as i32).clamp(-128, 127) as i8 as u8;
        }
    }
}

/// `w[o][i] += scale * sum_k up[o][k] * down[k][i]` for each row of a weight stored as `ty` (Q8_0 or
/// F32), `rows` x `cols`, spread over the cores.
fn add_delta(data: &mut [u8], ty: u32, rows: usize, cols: usize, up: &[f32], down: &[f32], rank: usize, scale: f32) {
    let row_bytes = if ty == GGML_TYPE_Q8_0 { cols / Q8_BLOCK * Q8_BLOCK_BYTES } else { cols * 4 };
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(32);
    let per = rows.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (chunk, block) in data.chunks_mut(per * row_bytes).enumerate() {
            s.spawn(move || {
                let mut w = vec![0f32; cols];
                for (j, row) in block.chunks_exact_mut(row_bytes).enumerate() {
                    let o = chunk * per + j;
                    if ty == GGML_TYPE_Q8_0 {
                        dequant_q8_0(row, &mut w);
                    } else {
                        for (v, c) in w.iter_mut().zip(row.chunks_exact(4)) {
                            *v = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                        }
                    }
                    for k in 0..rank {
                        let c = up[o * rank + k] * scale;
                        if c == 0.0 {
                            continue;
                        }
                        for (v, d) in w.iter_mut().zip(&down[k * cols..(k + 1) * cols]) {
                            *v += c * d;
                        }
                    }
                    if ty == GGML_TYPE_Q8_0 {
                        quant_q8_0(&w, row);
                    } else {
                        for (v, c) in w.iter().zip(row.chunks_exact_mut(4)) {
                            c.copy_from_slice(&v.to_le_bytes());
                        }
                    }
                }
            });
        }
    });
}

/// Writes `dest`: the GGUF `base` with the LoRA `lora` (diffusers / kohya `lora_down`/`lora_up`/`alpha`
/// names matching the GGUF's tensor names) folded in at `strength`. `progress(done, total)` after each
/// LoRA layer. Written to `dest.part` first, so an interrupted merge never looks finished. Returns the
/// number of layers merged; refuses a LoRA that matches none.
pub fn merge_lora_into_gguf(base: &Path, lora: &Path, dest: &Path, strength: f32, progress: &dyn Fn(usize, usize)) -> AppResult<usize> {
    let io = |what: &str, p: &Path, e: std::io::Error| AppError::io(what, p, e);
    let tensors = gguf_tensors(base).map_err(|e| io("read", base, e))?;
    let st = crate::lora::read_header(lora)?;
    // module -> (down, up, alpha)
    let mut modules: HashMap<String, (Option<&crate::lora::StTensor>, Option<&crate::lora::StTensor>, Option<&crate::lora::StTensor>)> = HashMap::new();
    for t in &st.tensors {
        let (m, part) = if let Some(m) = t.name.strip_suffix(".lora_down.weight") {
            (m, 0)
        } else if let Some(m) = t.name.strip_suffix(".lora_up.weight") {
            (m, 1)
        } else if let Some(m) = t.name.strip_suffix(".alpha") {
            (m, 2)
        } else {
            continue;
        };
        let e = modules.entry(m.to_string()).or_default();
        match part {
            0 => e.0 = Some(t),
            1 => e.1 = Some(t),
            _ => e.2 = Some(t),
        }
    }
    let mut work = Vec::new();
    for (m, (down, up, alpha)) in &modules {
        let (Some(down), Some(up)) = (down, up) else { continue };
        let Some(t) = tensors.get(&format!("{m}.weight")) else { continue };
        if !(t.ty == GGML_TYPE_Q8_0 || t.ty == GGML_TYPE_F32) || t.ne.len() != 2 {
            return Err(AppError::invalid(format!("{m} is stored in a format Kokon can't merge a LoRA into (only Q8_0 and F32).")));
        }
        let (cols, rows) = (t.ne[0] as usize, t.ne[1] as usize);
        let rank = down.shape.first().copied().unwrap_or(0) as usize;
        if rank == 0 || down.shape != [rank as u64, cols as u64] || up.shape != [rows as u64, rank as u64] || (t.ty == GGML_TYPE_Q8_0 && cols % Q8_BLOCK != 0) {
            return Err(AppError::invalid(format!("The LoRA's {m} doesn't fit the model ({:?} x {:?} for {rows} x {cols}).", up.shape, down.shape)));
        }
        work.push((m.clone(), t.clone(), *down, *up, *alpha, rows, cols, rank));
    }
    if work.is_empty() {
        return Err(AppError::invalid("None of the LoRA's layers exist in this model, so merging would change nothing."));
    }
    work.sort_by_key(|w| w.1.offset);

    let tmp = dest.with_extension("gguf.part");
    std::fs::copy(base, &tmp).map_err(|e| io("copy the model to", &tmp, e))?;
    let result = (|| -> AppResult<()> {
        let mut out = OpenOptions::new().read(true).write(true).open(&tmp).map_err(|e| io("open", &tmp, e))?;
        let mut lf = File::open(lora).map_err(|e| io("open", lora, e))?;
        let total = work.len();
        for (i, (_, t, down, up, alpha, rows, cols, rank)) in work.iter().enumerate() {
            let down_v = st_values(&mut lf, st.data_start, down)?;
            let up_v = st_values(&mut lf, st.data_start, up)?;
            let alpha = match alpha {
                Some(a) => st_values(&mut lf, st.data_start, a)?.first().copied().unwrap_or(*rank as f32),
                None => *rank as f32,
            };
            let scale = strength * alpha / *rank as f32;
            let row_bytes = if t.ty == GGML_TYPE_Q8_0 { cols / Q8_BLOCK * Q8_BLOCK_BYTES } else { cols * 4 };
            let mut data = vec![0u8; rows * row_bytes];
            out.seek(SeekFrom::Start(t.offset)).and_then(|_| out.read_exact(&mut data)).map_err(|e| io("read", &tmp, e))?;
            add_delta(&mut data, t.ty, *rows, *cols, &up_v, &down_v, *rank, scale);
            out.seek(SeekFrom::Start(t.offset)).and_then(|_| out.write_all(&data)).map_err(|e| io("write", &tmp, e))?;
            progress(i + 1, total);
        }
        out.sync_all().map_err(|e| io("write", &tmp, e))
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, dest).map_err(|e| io("save the merged model as", dest, e))?;
    Ok(work.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_round_trip() {
        for x in [0.0f32, 1.0, -2.5, 0.000123, 65504.0, 1e-7, -0.3333] {
            let back = f16_to_f32(f32_to_f16(x));
            assert!((back - x).abs() <= x.abs() * 1e-3 + 1e-7, "{x} -> {back}");
        }
        assert_eq!(f32_to_f16(1.0), 0x3c00);
        assert_eq!(f16_to_f32(0xc000), -2.0);
    }

    /// A GGUF with one 2 x 64 Q8_0 tensor and one F32 tensor, like the engine's files.
    fn write_gguf(path: &Path, w: &[f32]) {
        let mut b = Vec::new();
        b.extend(b"GGUF");
        b.extend(3u32.to_le_bytes());
        b.extend(2u64.to_le_bytes()); // tensors
        b.extend(1u64.to_le_bytes()); // kv
        let s = |b: &mut Vec<u8>, t: &str| {
            b.extend((t.len() as u64).to_le_bytes());
            b.extend(t.as_bytes());
        };
        s(&mut b, "general.architecture");
        b.extend(8u32.to_le_bytes());
        s(&mut b, "test");
        let row_bytes = 64 / 32 * 34;
        s(&mut b, "layer.weight");
        b.extend(2u32.to_le_bytes());
        b.extend(64u64.to_le_bytes());
        b.extend(2u64.to_le_bytes());
        b.extend(GGML_TYPE_Q8_0.to_le_bytes());
        b.extend(0u64.to_le_bytes());
        s(&mut b, "norm.weight");
        b.extend(1u32.to_le_bytes());
        b.extend(4u64.to_le_bytes());
        b.extend(GGML_TYPE_F32.to_le_bytes());
        b.extend(((2 * row_bytes) as u64).next_multiple_of(32).to_le_bytes());
        while b.len() % 32 != 0 {
            b.push(0);
        }
        let mut q = vec![0u8; 2 * row_bytes];
        for (r, row) in q.chunks_exact_mut(row_bytes).enumerate() {
            quant_q8_0(&w[r * 64..(r + 1) * 64], row);
        }
        b.extend(&q);
        while b.len() % 32 != 0 {
            b.push(0);
        }
        for v in [1.0f32, 2.0, 3.0, 4.0] {
            b.extend(v.to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }

    fn write_lora(path: &Path, down: &[f32], up: &[f32], alpha: f32) {
        let bf = |v: &[f32]| v.iter().flat_map(|x| ((x.to_bits() >> 16) as u16).to_le_bytes()).collect::<Vec<u8>>();
        let (d, u, a) = (bf(down), bf(up), bf(&[alpha]));
        let head = serde_json::json!({
            "layer.lora_down.weight": { "dtype": "BF16", "shape": [1, 64], "data_offsets": [0, d.len()] },
            "layer.lora_up.weight": { "dtype": "BF16", "shape": [2, 1], "data_offsets": [d.len(), d.len() + u.len()] },
            "layer.alpha": { "dtype": "BF16", "shape": [], "data_offsets": [d.len() + u.len(), d.len() + u.len() + a.len()] },
        });
        let h = serde_json::to_vec(&head).unwrap();
        let mut b = (h.len() as u64).to_le_bytes().to_vec();
        b.extend(h);
        b.extend(d);
        b.extend(u);
        b.extend(a);
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn merges_a_lora_into_q8_0_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let (base, lora, dest) = (dir.path().join("m.gguf"), dir.path().join("l.safetensors"), dir.path().join("out.gguf"));
        let w: Vec<f32> = (0..128).map(|i| ((i as f32) * 0.37).sin()).collect();
        write_gguf(&base, &w);
        let down: Vec<f32> = (0..64).map(|i| if i % 2 == 0 { 0.5 } else { -0.25 }).collect();
        let up = [1.0f32, -2.0];
        write_lora(&lora, &down, &up, 0.5); // rank 1: scale = 0.5
        let calls = std::cell::Cell::new(0);
        let n = merge_lora_into_gguf(&base, &lora, &dest, 1.0, &|d, t| {
            assert_eq!(t, 1);
            calls.set(d);
        })
        .unwrap();
        assert_eq!((n, calls.get()), (1, 1));
        assert!(!dest.with_extension("gguf.part").exists());
        assert_eq!(std::fs::metadata(&dest).unwrap().len(), std::fs::metadata(&base).unwrap().len(), "same layout");
        let t = gguf_tensors(&dest).unwrap();
        let bytes = std::fs::read(&dest).unwrap();
        let l = &t["layer.weight"];
        let mut got = vec![0f32; 128];
        for r in 0..2 {
            let at = l.offset as usize + r * 68;
            dequant_q8_0(&bytes[at..at + 68], &mut got[r * 64..(r + 1) * 64]);
        }
        for r in 0..2 {
            for i in 0..64 {
                let want = w[r * 64 + i] + 0.5 * up[r] * down[i];
                assert!((got[r * 64 + i] - want).abs() < 0.02, "row {r} col {i}: {} vs {want}", got[r * 64 + i]);
            }
        }
        // The other tensor is untouched.
        let n = &t["norm.weight"];
        assert_eq!(&bytes[n.offset as usize..n.offset as usize + 16], [1.0f32, 2.0, 3.0, 4.0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>().as_slice());
    }

    #[test]
    fn a_lora_for_another_model_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (base, lora, dest) = (dir.path().join("m.gguf"), dir.path().join("l.safetensors"), dir.path().join("out.gguf"));
        write_gguf(&base, &vec![0.1; 128]);
        let head = serde_json::json!({ "other.lora_down.weight": { "dtype": "BF16", "shape": [1, 2], "data_offsets": [0, 4] }, "other.lora_up.weight": { "dtype": "BF16", "shape": [2, 1], "data_offsets": [4, 8] } });
        let h = serde_json::to_vec(&head).unwrap();
        let mut b = (h.len() as u64).to_le_bytes().to_vec();
        b.extend(h);
        b.extend([0u8; 8]);
        std::fs::write(&lora, b).unwrap();
        assert!(merge_lora_into_gguf(&base, &lora, &dest, 1.0, &|_, _| {}).is_err());
        assert!(!dest.exists() && !dest.with_extension("gguf.part").exists());
    }
}
