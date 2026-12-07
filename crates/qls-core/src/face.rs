//! Fork: finds faces for the Fix faces pass (like ADetailer): face_yolov8s from Bingsu/adetailer
//! (Apache-2.0), exported to ONNX (`catalog::FACE_DETECTOR`), run with tract on the CPU. A large
//! image is also searched in overlapping tiles: letterboxed whole to 640 px, a face in a group photo
//! is only a few pixels and is missed.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use image::{GrayImage, Luma, RgbaImage, imageops, imageops::FilterType};
use tract_onnx::prelude::*;

const SIDE: u32 = 640;
const MIN_SCORE: f32 = 0.35;
const NMS_IOU: f32 = 0.45;

type Model = Arc<TypedRunnableModel>;

pub struct FaceDetector {
    model: Model,
}

/// A face in image pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceBox {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub score: f32,
}

impl FaceBox {
    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }
    fn iou(&self, o: &FaceBox) -> f32 {
        let (ix, iy) = (
            (self.x1.min(o.x1) - self.x0.max(o.x0)).max(0.0),
            (self.y1.min(o.y1) - self.y0.max(o.y0)).max(0.0),
        );
        let inter = ix * iy;
        inter / (self.width() * self.height() + o.width() * o.height() - inter).max(1e-6)
    }
}

impl FaceDetector {
    pub fn load(path: &Path) -> TractResult<Self> {
        let model = tract_onnx::onnx()
            .model_for_path(path)?
            .with_input_fact(0, f32::fact([1, 3, SIDE as usize, SIDE as usize]).into())?
            .into_optimized()?
            .into_runnable()?;
        Ok(Self { model })
    }

    /// Faces in `img`, best first.
    pub fn detect(&self, img: &RgbaImage) -> TractResult<Vec<FaceBox>> {
        let (w, h) = img.dimensions();
        let mut found = self.run(img, 0, 0, w, h)?;
        // Tiles about half the image wide, overlapping by a fifth, when the whole would shrink a lot.
        if w.max(h) > SIDE * 2 {
            let tile = ((w.max(h) as f32 / 2.0) * 1.2).round() as u32;
            let tile = tile.min(w.max(h));
            let steps = |len: u32| -> Vec<u32> {
                if len <= tile {
                    return vec![0];
                }
                let n = (len as f32 / (tile as f32 * 0.8)).ceil() as u32;
                (0..n)
                    .map(|i| {
                        ((len - tile) as f32 * i as f32 / (n - 1).max(1) as f32).round() as u32
                    })
                    .collect()
            };
            for y in steps(h) {
                for x in steps(w) {
                    found.extend(self.run(img, x, y, tile.min(w - x), tile.min(h - y))?);
                }
            }
        }
        Ok(nms(found))
    }

    /// Faces in one region of `img`, in image pixels.
    fn run(
        &self,
        img: &RgbaImage,
        rx: u32,
        ry: u32,
        rw: u32,
        rh: u32,
    ) -> TractResult<Vec<FaceBox>> {
        let crop = imageops::crop_imm(img, rx, ry, rw, rh).to_image();
        let s = SIDE as f32 / rw.max(rh) as f32;
        let (nw, nh) = (
            ((rw as f32 * s).round() as u32).clamp(1, SIDE),
            ((rh as f32 * s).round() as u32).clamp(1, SIDE),
        );
        let small = imageops::resize(&crop, nw, nh, FilterType::Triangle);
        let (dx, dy) = ((SIDE - nw) / 2, (SIDE - nh) / 2);
        let input: Tensor = tract_ndarray::Array4::from_shape_fn(
            (1, 3, SIDE as usize, SIDE as usize),
            |(_, c, y, x)| {
                let (x, y) = (x as u32, y as u32);
                if x < dx || y < dy || x >= dx + nw || y >= dy + nh {
                    114.0 / 255.0
                } else {
                    small.get_pixel(x - dx, y - dy)[c] as f32 / 255.0
                }
            },
        )
        .into();
        let out = self.model.run(tvec!(input.into()))?;
        let o = out[0].clone().into_tensor();
        let o = o.to_plain_array_view::<f32>()?;
        let n = o.shape()[2];
        let mut boxes = Vec::new();
        for i in 0..n {
            let score = o[[0, 4, i]];
            if score < MIN_SCORE {
                continue;
            }
            let (cx, cy, bw, bh) = (o[[0, 0, i]], o[[0, 1, i]], o[[0, 2, i]], o[[0, 3, i]]);
            let to_img = |vx: f32, vy: f32| {
                (
                    rx as f32 + (vx - dx as f32) / s,
                    ry as f32 + (vy - dy as f32) / s,
                )
            };
            let (x0, y0) = to_img(cx - bw / 2.0, cy - bh / 2.0);
            let (x1, y1) = to_img(cx + bw / 2.0, cy + bh / 2.0);
            boxes.push(FaceBox {
                x0: x0.max(0.0),
                y0: y0.max(0.0),
                x1: x1.min(img.width() as f32),
                y1: y1.min(img.height() as f32),
                score,
            });
        }
        Ok(boxes)
    }
}

/// Keeps the best of overlapping boxes (also a face seen whole and in a tile). A box mostly inside
/// a better one (a tile's cut-off half of a face) goes too.
fn nms(mut boxes: Vec<FaceBox>) -> Vec<FaceBox> {
    boxes.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut keep: Vec<FaceBox> = Vec::new();
    for b in boxes {
        let inside = |k: &FaceBox| {
            let (ix, iy) = (
                (b.x1.min(k.x1) - b.x0.max(k.x0)).max(0.0),
                (b.y1.min(k.y1) - b.y0.max(k.y0)).max(0.0),
            );
            ix * iy > 0.6 * b.width() * b.height()
        };
        if keep.iter().all(|k| k.iou(&b) < NMS_IOU && !inside(k)) {
            keep.push(b);
        }
    }
    keep
}

/// The faces worth a Fix faces pass, largest first: drawn smaller than [`MAX_FACE`] px by the model
/// (`model_side` px is the model's image across the longer side; larger faces came out fine) and
/// larger than [`MIN_FACE`] (crowds far away), at most [`MAX_FACES`].
pub fn worth_fixing(faces: &[FaceBox], image_side: u32, model_side: u32) -> Vec<FaceBox> {
    let k = model_side as f32 / image_side.max(1) as f32;
    let mut out: Vec<FaceBox> = faces
        .iter()
        .copied()
        .filter(|f| {
            let drawn = f.width().max(f.height()) * k;
            (MIN_FACE..MAX_FACE).contains(&drawn) && f.score >= FIX_SCORE
        })
        .collect();
    out.sort_by(|a, b| (b.width() * b.height()).total_cmp(&(a.width() * a.height())));
    out.truncate(MAX_FACES);
    out
}

/// A face drawn this large by the model already has clear eyes (the smeared ones in group photos
/// were 40-150 px faces at ~1 MP); a pass draws a face at about 450 px.
pub const MAX_FACE: f32 = 240.0;
/// Smaller faces are too far away to matter, and a pass would invent one.
pub const MIN_FACE: f32 = 14.0;
pub const MAX_FACES: usize = 8;
/// Surer than finding needs: a pass on something that is not a face paints one in.
const FIX_SCORE: f32 = 0.5;

/// The painted area of a Fix faces pass: a soft ellipse a little larger than the face (hair line,
/// chin), so the redrawn face blends into the head it sits on.
pub fn face_mask(w: u32, h: u32, f: &FaceBox) -> GrayImage {
    let (cx, cy) = ((f.x0 + f.x1) / 2.0, (f.y0 + f.y1) / 2.0);
    let (rx, ry) = (
        (f.width() / 2.0 * 1.15).max(4.0),
        (f.height() / 2.0 * 1.2).max(4.0),
    );
    GrayImage::from_fn(w, h, |x, y| {
        let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
        let d = (dx * dx + dy * dy).sqrt();
        // Full inside 0.85 of the ellipse, fading to nothing at its edge.
        Luma([(((1.0 - d) / 0.15).clamp(0.0, 1.0) * 255.0) as u8])
    })
}

/// Whether the face area of `img` is (nearly) the same as in `source` of the same size: an edit
/// that kept it (keep_unchanged) needs no pass on it.
pub fn unchanged(img: &RgbaImage, source: &RgbaImage, f: &FaceBox) -> bool {
    if img.dimensions() != source.dimensions() {
        return false;
    }
    let (x0, y0) = (f.x0.max(0.0) as u32, f.y0.max(0.0) as u32);
    let (x1, y1) = (
        (f.x1 as u32).min(img.width()),
        (f.y1 as u32).min(img.height()),
    );
    let (mut sum, mut n) = (0u64, 0u64);
    for y in y0..y1 {
        for x in x0..x1 {
            let (a, b) = (img.get_pixel(x, y), source.get_pixel(x, y));
            sum += (0..3)
                .map(|c| (a[c] as i32 - b[c] as i32).unsigned_abs() as u64)
                .sum::<u64>();
            n += 3;
        }
    }
    n > 0 && (sum as f64 / n as f64) < 3.0
}

/// The detector from `path`, loaded once (a few hundred ms) and kept for later jobs.
pub fn shared(path: &Path) -> TractResult<Arc<FaceDetector>> {
    static LOADED: Mutex<Option<(PathBuf, Arc<FaceDetector>)>> = Mutex::new(None);
    let mut g = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, d)) = g.as_ref() {
        if p == path {
            return Ok(d.clone());
        }
    }
    let d = Arc::new(FaceDetector::load(path)?);
    *g = Some((path.to_path_buf(), d.clone()));
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_boxes_keep_the_best() {
        let b = |x0: f32, s: f32| FaceBox {
            x0,
            y0: 0.0,
            x1: x0 + 100.0,
            y1: 100.0,
            score: s,
        };
        let kept = nms(vec![
            b(0.0, 0.5),
            b(10.0, 0.9),
            b(300.0, 0.6),
            FaceBox {
                x0: 12.0,
                y0: 0.0,
                x1: 50.0,
                y1: 50.0,
                score: 0.95,
            },
        ]);
        assert_eq!(kept.len(), 3, "{kept:?}");
        assert_eq!(kept[0].score, 0.95);
        assert!(kept.iter().any(|k| k.x0 == 300.0));
    }

    /// With the exported model (KOKON_FACE_MODEL=path/face_yolov8s.onnx, KOKON_FACE_IMAGES=dir with
    /// Ultralytics' bus.jpg and zidane.jpg): the faces Ultralytics itself finds.
    #[test]
    #[ignore]
    fn finds_the_faces_ultralytics_finds() {
        let det =
            FaceDetector::load(Path::new(&std::env::var("KOKON_FACE_MODEL").unwrap())).unwrap();
        let dir = std::path::PathBuf::from(std::env::var("KOKON_FACE_IMAGES").unwrap());
        // Ultralytics 8.3.40, face_yolov8s.pt, conf 0.3: bus.jpg and zidane.jpg.
        for (file, expected) in [
            (
                "bus.jpg",
                vec![[114.0, 417.0, 155.0, 469.0], [271.0, 420.0, 307.0, 471.0]],
            ),
            (
                "zidane.jpg",
                vec![[911.0, 101.0, 1056.0, 280.0], [542.0, 241.0, 663.0, 446.0]],
            ),
        ] {
            let img = image::open(dir.join(file)).unwrap().to_rgba8();
            let t = std::time::Instant::now();
            let found = det.detect(&img).unwrap();
            println!("{file}: {found:?} in {:?}", t.elapsed());
            for e in expected {
                assert!(
                    found.iter().any(|f| (f.x0 - e[0]).abs() < 8.0
                        && (f.y0 - e[1]).abs() < 8.0
                        && (f.x1 - e[2]).abs() < 8.0
                        && (f.y1 - e[3]).abs() < 8.0),
                    "{file}: {e:?} not in {found:?}"
                );
            }
        }
    }

    fn face(x: f32, y: f32, side: f32, score: f32) -> FaceBox {
        FaceBox {
            x0: x,
            y0: y,
            x1: x + side,
            y1: y + side,
            score,
        }
    }

    #[test]
    fn only_small_sure_faces_get_a_pass() {
        // A 3000 px photo the model drew at 1500 px: faces count at half their size.
        let faces = [
            face(0.0, 0.0, 1000.0, 0.9),
            face(0.0, 0.0, 200.0, 0.9),
            face(0.0, 0.0, 20.0, 0.9),
            face(0.0, 0.0, 300.0, 0.4),
        ];
        let fix = worth_fixing(&faces, 3000, 1500);
        assert_eq!(fix, vec![faces[1]]);
        let many: Vec<FaceBox> = (0..20)
            .map(|i| face(i as f32, 0.0, 100.0 + i as f32, 0.9))
            .collect();
        let fix = worth_fixing(&many, 2000, 2000);
        assert_eq!(fix.len(), MAX_FACES);
        assert_eq!(fix[0].width(), 119.0, "largest first");
    }

    #[test]
    fn the_mask_covers_the_face_and_fades_out() {
        let m = face_mask(200, 200, &face(80.0, 80.0, 40.0, 0.9));
        assert_eq!(m.get_pixel(100, 100)[0], 255);
        assert_eq!(m.get_pixel(5, 5)[0], 0);
        assert!(m.get_pixel(100, 79)[0] > 200, "a little above the box");
    }

    #[test]
    fn a_kept_face_is_seen_as_unchanged() {
        let a = RgbaImage::from_pixel(50, 50, image::Rgba([100, 120, 140, 255]));
        let mut b = a.clone();
        let f = face(10.0, 10.0, 20.0, 0.9);
        assert!(unchanged(&b, &a, &f));
        b.put_pixel(15, 15, image::Rgba([0, 0, 0, 255]));
        for x in 10..30 {
            b.put_pixel(x, 20, image::Rgba([0, 0, 0, 255]));
        }
        assert!(!unchanged(&b, &a, &f));
    }
}
