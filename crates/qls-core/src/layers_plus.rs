//! Fork: Layer+ — splits a photo into transparent layers with Ming-Image-0.2-Design-Layer
//! (inclusionAI, MIT): the model returns the whole picture and one RGBA image per layer, front to
//! back, the background last, with what was hidden filled in. It works at about 0.25 or 1 MP
//! (`Detail`), so the layers are enlarged to the photo's size and every pixel where a layer can be
//! seen in the photo is taken from the photo itself: only the parts the model filled in are its own.
//! The engine runs it (engine.rs, `run_layers_plus`); the layer document is made in the UI.

use image::{imageops, imageops::FilterType, RgbaImage};
use serde::{Deserialize, Serialize};

/// What the user asks Layer+ for (`GenerationRequest::layers_plus`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LayersPlus {
    /// Objects the user picked, front to back, in the photo's pixels. Empty: the model chooses.
    pub boxes: Vec<NamedBox>,
    /// Layers wanted when neither boxes nor descriptions are given (the background included); 2..=8.
    pub count: Option<u32>,
    /// The layers in words, front to back ("The tree", "The lake"), when no box is given. A
    /// background layer is added unless the last one is the background.
    pub layers: Vec<String>,
    /// Render at ~1 MP instead of ~0.25 MP: cleaner edges and fill, about 4x slower.
    pub detail: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct NamedBox {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Fewest and most layers Layer+ makes (the background included). Ming's examples go up to 8.
pub const MIN_LAYERS: u32 = 2;
pub const MAX_LAYERS: u32 = 8;
/// Layers made when the user gives neither boxes nor a count.
pub const DEFAULT_LAYERS: u32 = 4;
/// Steps and guidance as in Ming's layer profile and LayerGen's workflow (RTX 3090, 2026-12-09:
/// 576x416, 6 layers, 36 s; the same split as with the BF16 text encoder).
pub const STEPS: u32 = 12;
pub const CFG: f32 = 2.0;

/// The sizes Ming was trained at (bailingmm_utils.py, `ASPECT_RATIO_512` and `_1024`), as (w, h).
const SIZES_512: &[(u32, u32)] = &[
    (256, 1024), (256, 992), (256, 960), (256, 928), (288, 896), (288, 864), (288, 832), (320, 800),
    (320, 768), (352, 736), (352, 704), (352, 672), (384, 704), (384, 672), (384, 640), (416, 640),
    (416, 608), (416, 576), (448, 576), (448, 544), (480, 544), (480, 512), (512, 512), (512, 480),
    (544, 480), (544, 448), (576, 448), (576, 416), (608, 416), (640, 416), (640, 384), (672, 384),
    (704, 384), (704, 352), (736, 352), (768, 320), (800, 320), (832, 288), (864, 288), (896, 288),
    (928, 256), (960, 256), (992, 256), (1024, 256),
];
const SIZES_1024: &[(u32, u32)] = &[
    (512, 2048), (512, 1984), (512, 1920), (512, 1856), (576, 1792), (576, 1728), (576, 1664), (640, 1600),
    (640, 1536), (704, 1472), (704, 1408), (704, 1344), (768, 1376), (720, 1280), (768, 1360), (768, 1344),
    (768, 1280), (816, 1312), (800, 1280), (832, 1280), (832, 1264), (832, 1248), (848, 1264), (832, 1216),
    (864, 1232), (832, 1152), (896, 1200), (864, 1152), (896, 1184), (896, 1152), (896, 1120), (928, 1152),
    (896, 1088), (960, 1088), (960, 1024), (1024, 1040), (1024, 1024), (1024, 960), (1088, 960), (1088, 896),
    (1152, 928), (1120, 896), (1168, 912), (1152, 896), (1152, 864), (1200, 896), (1152, 832), (1216, 832),
    (1264, 848), (1248, 832), (1280, 800), (1280, 768), (1344, 768), (1360, 768), (1280, 720), (1408, 704),
    (1472, 704), (1536, 640), (1600, 640), (1664, 576), (1728, 576), (1792, 576), (1856, 512), (1920, 512),
    (1984, 512), (2048, 512),
];

/// The trained size closest to the photo's shape. The photo is stretched to it (at most a few
/// percent) and the layers back, so nothing is cropped.
pub fn model_size(width: u32, height: u32, detail: bool) -> (u32, u32) {
    let aspect = (width.max(1) as f64 / height.max(1) as f64).ln();
    let sizes = if detail { SIZES_1024 } else { SIZES_512 };
    sizes
        .iter()
        .copied()
        .min_by(|a, b| {
            let da = ((a.0 as f64 / a.1 as f64).ln() - aspect).abs();
            let db = ((b.0 as f64 / b.1 as f64).ln() - aspect).abs();
            da.total_cmp(&db)
        })
        .unwrap_or((512, 512))
}

/// How many layers the model is asked for, the background included.
pub fn layer_count(spec: &LayersPlus) -> u32 {
    if !spec.boxes.is_empty() {
        (spec.boxes.len() as u32 + 1).min(MAX_LAYERS)
    } else if !described(spec).is_empty() {
        described(spec).len() as u32
    } else {
        spec.count.unwrap_or(DEFAULT_LAYERS).clamp(MIN_LAYERS, MAX_LAYERS)
    }
}

/// The described layers, front to back, ending with the background (added when missing), at most
/// [`MAX_LAYERS`]. Text pasted as "Layer 1: … Layer 2: …" on one line is split too.
pub fn described(spec: &LayersPlus) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in &spec.layers {
        for part in split_layer_list(entry) {
            let part = part.trim().trim_end_matches('.').trim();
            if !part.is_empty() {
                out.push(part.to_string());
            }
        }
    }
    if out.is_empty() {
        return out;
    }
    let ends_with_background = out.last().is_some_and(|l| l.to_lowercase().contains("background"));
    out.truncate(MAX_LAYERS as usize - usize::from(!ends_with_background));
    if !ends_with_background {
        out.push("Background. The remaining background".into());
    }
    out
}

/// "Layer 1: The tree Layer 2: the lake" -> ["The tree", "the lake"]; any other text is one layer.
fn split_layer_list(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find("layer") {
        let at = from + i;
        let rest = &lower[at + 5..];
        let digits = rest.trim_start().chars().take_while(|c| c.is_ascii_digit()).count();
        let gap = rest.len() - rest.trim_start().len();
        let after = &rest[gap + digits..];
        if digits > 0 && after.trim_start().starts_with(':') {
            let colon = at + 5 + gap + digits + (after.len() - after.trim_start().len()) + 1;
            cuts.push((at, colon));
            from = colon;
        } else {
            from = at + 5;
        }
    }
    if cuts.is_empty() {
        return text.lines().map(str::to_string).collect();
    }
    cuts.iter().enumerate().map(|(i, &(_, start))| text[start..cuts.get(i + 1).map_or(text.len(), |c| c.0)].to_string()).collect()
}

/// The prompt in the form Ming-Image-Layer was trained on (LayerGen's): with boxes, one line per
/// object (xyxy on a 0-999 grid) and the background last; without, only the number of layers.
pub fn prompt(spec: &LayersPlus, width: u32, height: u32) -> String {
    let n = layer_count(spec);
    if spec.boxes.is_empty() {
        let layers = described(spec);
        if layers.is_empty() {
            return format!("Decompose this image into {n} layers.");
        }
        // Ming's plan format (Ming-Image README, "Layer-decomposition prompt rewriting").
        let mut out = format!("Decompose this image into {n} layers with the following specifications:\n\nNumber of layers: {n}\n");
        for (i, l) in layers.iter().enumerate() {
            let text = if l.to_lowercase().starts_with("background") { capitalize(l.trim_end_matches('.')) } else { sentence(l) };
            out += &format!("Layer {}: {text}.\n", i + 1);
        }
        return out.trim_end().to_string();
    }
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let grid = |v: f32, side: f32| ((v / side) * 999.0).round().clamp(0.0, 999.0) as u32;
    let mut out = format!("Decompose this image into {n} layers with the following specifications:\n\nNumber of layers: {n}\n");
    for (i, b) in spec.boxes.iter().take(n as usize - 1).enumerate() {
        let name = b.name.trim();
        let target = if name.is_empty() { format!("Object {}", i + 1) } else { sentence(name) };
        out += &format!(
            "Layer {}: The foreground element at bbox [{}, {}, {}, {}] (normalized 0-999 coordinates on a 1000x1000 scale, xyxy); target: {target}.\n",
            i + 1,
            grid(b.x, w),
            grid(b.y, h),
            grid(b.x + b.w, w),
            grid(b.y + b.h, h),
        );
    }
    out += &format!("Layer {n}: The remaining background.");
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// "lamp" -> "The lamp"; a name that already reads as a phrase is kept.
fn sentence(name: &str) -> String {
    let name = name.trim_end_matches('.');
    let lower = name.to_lowercase();
    if ["the ", "a ", "an "].iter().any(|p| lower.starts_with(p)) {
        capitalize(name)
    } else {
        format!("The {name}")
    }
}

/// The photo as the model reads it: stretched to `size`, opaque.
pub fn model_input(photo: &RgbaImage, size: (u32, u32)) -> RgbaImage {
    let mut img = imageops::resize(photo, size.0, size.1, FilterType::Lanczos3);
    for p in img.pixels_mut() {
        p[3] = 255;
    }
    img
}

/// The layers at the photo's size, front to back with the background last (`layers` from the
/// model, without its whole-picture image). Where a layer shows in the photo (nothing in front of
/// it), its colour is the photo's; the rest is the model's fill. The background is opaque.
pub fn compose(photo: &RgbaImage, layers: &[RgbaImage]) -> Vec<RgbaImage> {
    let (w, h) = photo.dimensions();
    let n = layers.len();
    let mut out: Vec<RgbaImage> = layers.iter().map(|l| imageops::resize(l, w, h, FilterType::Lanczos3)).collect();
    // How much of each pixel is still uncovered by the layers in front, going back.
    let mut open = vec![1.0f32; (w * h) as usize];
    for (i, layer) in out.iter_mut().enumerate() {
        let background = i + 1 == n;
        for (k, (px, photo_px)) in layer.pixels_mut().zip(photo.pixels()).enumerate() {
            let a = if background { 1.0 } else { px[3] as f32 / 255.0 };
            // The share of this pixel that the photo shows of this layer.
            let seen = (a * open[k]).clamp(0.0, 1.0);
            // Photo colour where the layer is clearly the visible one; the model's in between.
            let t = ((seen - 0.5) / 0.4).clamp(0.0, 1.0);
            for c in 0..3 {
                px[c] = (px[c] as f32 * (1.0 - t) + photo_px[c] as f32 * t).round() as u8;
            }
            if background {
                px[3] = 255;
            }
            open[k] *= 1.0 - a;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trained_size_follows_the_shape() {
        assert_eq!(model_size(1200, 866, false), (576, 416));
        assert_eq!(model_size(3000, 3000, true), (1024, 1024));
        assert_eq!(model_size(1080, 1920, true), (720, 1280));
        assert_eq!(model_size(100, 10_000, false), (256, 1024));
    }

    #[test]
    fn prompts_name_each_box_and_end_with_the_background() {
        let spec = LayersPlus {
            boxes: vec![NamedBox { name: "cat figurine".into(), x: 0.0, y: 0.0, w: 500.0, h: 250.0 }, NamedBox { name: "The vase".into(), x: 500.0, y: 250.0, w: 500.0, h: 250.0 }],
            ..Default::default()
        };
        let p = prompt(&spec, 1000, 500);
        assert!(p.starts_with("Decompose this image into 3 layers with the following specifications:\n\nNumber of layers: 3\n"));
        assert!(p.contains("Layer 1: The foreground element at bbox [0, 0, 500, 500] (normalized 0-999 coordinates on a 1000x1000 scale, xyxy); target: The cat figurine.\n"));
        assert!(p.contains("Layer 2: The foreground element at bbox [500, 500, 999, 999]"));
        assert!(p.contains("target: The vase.\n"));
        assert!(p.ends_with("Layer 3: The remaining background."));
        assert_eq!(prompt(&LayersPlus { count: Some(3), ..Default::default() }, 10, 10), "Decompose this image into 3 layers.");
        assert_eq!(layer_count(&LayersPlus { count: Some(40), ..Default::default() }), MAX_LAYERS);
    }

    #[test]
    fn layers_can_be_described_in_words() {
        let spec = LayersPlus { layers: vec!["Layer 1: The tree Layer 2: the lake Layer 3: the cottage".into()], ..Default::default() };
        assert_eq!(described(&spec), vec!["The tree", "the lake", "the cottage", "Background. The remaining background"]);
        assert_eq!(layer_count(&spec), 4);
        assert_eq!(
            prompt(&spec, 10, 10),
            "Decompose this image into 4 layers with the following specifications:\n\nNumber of layers: 4\nLayer 1: The tree.\nLayer 2: The lake.\nLayer 3: The cottage.\nLayer 4: Background. The remaining background."
        );
        let lines = LayersPlus { layers: vec!["red car".into(), "".into(), "Background with hills".into()], ..Default::default() };
        assert_eq!(described(&lines), vec!["red car", "Background with hills"]);
        assert!(prompt(&lines, 10, 10).contains("Layer 1: The red car.\nLayer 2: Background with hills."));
    }

    #[test]
    fn visible_parts_keep_the_photo_and_hidden_ones_the_fill() {
        let photo = RgbaImage::from_pixel(4, 1, image::Rgba([200, 0, 0, 255]));
        // Front layer covers the left half; the background was filled in grey.
        let mut front = RgbaImage::from_pixel(4, 1, image::Rgba([10, 10, 10, 0]));
        front.put_pixel(0, 0, image::Rgba([10, 10, 10, 255]));
        front.put_pixel(1, 0, image::Rgba([10, 10, 10, 255]));
        let back = RgbaImage::from_pixel(4, 1, image::Rgba([90, 90, 90, 255]));
        let out = compose(&photo, &[front, back]);
        assert_eq!(out[0].get_pixel(0, 0).0, [200, 0, 0, 255], "the front layer as the photo shows it");
        assert_eq!(out[0].get_pixel(3, 0)[3], 0, "transparent stays transparent");
        assert_eq!(out[1].get_pixel(0, 0).0, [90, 90, 90, 255], "behind the front layer: the model's fill");
        assert_eq!(out[1].get_pixel(3, 0).0, [200, 0, 0, 255], "the visible background: the photo");
    }
}
