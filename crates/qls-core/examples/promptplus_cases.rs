//! Writes the Prompt+ requests Kokon would send for a fixed set of test requests, for every model and
//! every kind of Prompt+ text (new image, edit, combine, painted area, Expand), with the views it would
//! show for painted areas and Expand. For comparing instructions and writer models outside the app.
//! `cargo run -p qls-core --example promptplus_cases -- <images_dir> <out_dir>`
//! `images_dir`: woman.png (a woman reading in an armchair, a cat on her lap, a radio on a side table,
//! 1024x1024), market.png (a street market with signs), fox.png, watercolor.png.

use image::{GrayImage, Luma};
use qls_core::config::{self, AppConfig};
use qls_core::enhancer::{self, PromptKind};
use qls_core::geometry::{ExpansionUnits, Size};
use qls_core::planner::{
    GenerationRequest, InpaintAction, Mode, OutpaintSpec, Quality, ResolvedMode, plan,
};
use qls_core::{engine, imaging, pipeline, sdcpp};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The models and which kinds each one has (H3 left out: its licence; SenseNova takes no input images).
const MODELS: &[(&str, &[&str])] = &[
    (
        config::OFFICIAL_PROFILE_ID,
        &["new", "edit", "compose", "area", "expand"],
    ),
    (
        config::FLUX3_PROFILE_ID,
        &["new", "edit", "compose", "area", "expand"],
    ),
    (
        config::FIBO2_DEV_PROFILE_ID,
        &["new", "edit", "compose", "area", "expand"],
    ),
    (config::KREA2_PROFILE_ID, &["new", "area", "expand"]),
    (config::MOSS_PROFILE_ID, &["new", "area", "expand"]),
    (config::JUGGERNAUT_PROFILE_ID, &["new", "area", "expand"]),
    (config::MOSS_FRAME_PROFILE_ID, &["new"]),
    (config::SENSENOVA_PROFILE_ID, &["new"]),
];

const NEW: &[(&str, &str)] = &[
    (
        "n1-cat",
        "a cat sleeping on a windowsill while it rains outside",
    ),
    (
        "n2-apples",
        "Drei rote Äpfel und eine Birne auf einem alten Holztisch, Morgenlicht",
    ),
    (
        "n3-poster",
        "Poster für einen Jazzabend: Titel \"Blue Note Nights\", darunter \"Freitag 21 Uhr\", ein Saxophonist im Gegenlicht",
    ),
    (
        "n4-market",
        "a busy night market in Taipei with food stalls, families and a parked scooter",
    ),
];

/// (id, images, prompt, mode).
const EDITS: &[(&str, &[&str], &str, ResolvedMode)] = &[
    (
        "e1-remove",
        &["woman.png"],
        "remove the cat",
        ResolvedMode::Edit,
    ),
    (
        "e2-winter",
        &["woman.png"],
        "mach daraus eine Winternacht, draußen schneit es",
        ResolvedMode::Edit,
    ),
    (
        "e3-sign",
        &["market.png"],
        "change the big sign at the top left so it reads \"FRESH MARKET\"",
        ResolvedMode::Edit,
    ),
    (
        "e4-shoot",
        &["woman.png"],
        "put her in a sunny Paris café, like a magazine photo shoot",
        ResolvedMode::Edit,
    ),
    (
        "e5-place",
        &["woman.png", "fox.png"],
        "put the fox from the second image on the rug next to the armchair",
        ResolvedMode::MultiReference,
    ),
];

const COMPOSE: &[(&str, &[&str], &str)] = &[
    (
        "c1-forest",
        &["woman.png", "fox.png"],
        "she walks through a snowy forest with the fox at her side",
    ),
    (
        "c2-style",
        &["fox.png", "watercolor.png"],
        "the fox curled up by a fireplace, painted in the style of the second picture",
    ),
];

/// (id, image, x0, y0, x1, y1, action, words) on woman.png.
const AREAS: &[(&str, u32, u32, u32, u32, InpaintAction, &str)] = &[
    ("a1-remove", 150, 360, 445, 695, InpaintAction::Remove, ""),
    (
        "a2-replace",
        866,
        240,
        1024,
        430,
        InpaintAction::Replace,
        "a small brass table lamp",
    ),
    (
        "a3-add",
        760,
        840,
        1020,
        1020,
        InpaintAction::Add,
        "a sleeping golden retriever",
    ),
];

/// (id, image, left %, right %, words).
const EXPANDS: &[(&str, &str, f64, f64, &str)] = &[
    ("x1-right", "woman.png", 0.0, 50.0, ""),
    (
        "x2-wide",
        "market.png",
        30.0,
        30.0,
        "more stalls and string lights",
    ),
];

const SEEDS: [i64; 2] = [11, 22];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (src, out) = (PathBuf::from(&a[1]), PathBuf::from(&a[2]));
    std::fs::create_dir_all(&out).unwrap();
    let mut cases: Vec<Value> = Vec::new();
    for (profile, kinds) in MODELS {
        let mut cfg = AppConfig::default();
        cfg.active_profile = profile.to_string();
        assert_eq!(cfg.profile().id, *profile, "profile {profile}");
        let vision = cfg.profile().recommended_settings.prompt_vision;
        let rs = cfg.profile().recommended_settings.clone();
        let mut push = |case: &str,
                        kind: &str,
                        seed: i64,
                        req: sdcpp::TextGenRequest,
                        images: Vec<String>,
                        extra: Value| {
            let mut v = json!({
                "model": profile, "kind": kind, "case": case, "seed": seed,
                "system_prompt": req.system_prompt, "prompt": req.prompt, "images": images,
                "max_tokens": req.max_tokens, "sampling": req.sampling,
            });
            if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
                o.extend(e.clone());
            }
            cases.push(v);
        };
        for kind in *kinds {
            for &seed in &SEEDS {
                match *kind {
                    "new" => {
                        for (id, p) in NEW {
                            push(
                                id,
                                "new",
                                seed,
                                enhancer::request(
                                    &cfg,
                                    ResolvedMode::Generate,
                                    p,
                                    vec![],
                                    seed,
                                    vision,
                                ),
                                vec![],
                                json!({}),
                            );
                        }
                    }
                    "edit" => {
                        for (id, imgs, p, mode) in EDITS {
                            let r = enhancer::request(
                                &cfg,
                                *mode,
                                p,
                                vec!["X".into(); imgs.len()],
                                seed,
                                vision,
                            );
                            let shown = if r.images.is_empty() {
                                vec![]
                            } else {
                                imgs.iter().map(|s| s.to_string()).collect()
                            };
                            push(id, "edit", seed, r, shown, json!({}));
                        }
                    }
                    "compose" => {
                        for (id, imgs, p) in COMPOSE {
                            if vision {
                                // Step 1 per reference, then step 2 with "{label1}", "{label2}" filled in.
                                let labels: Vec<String> =
                                    (1..=imgs.len()).map(|i| format!("{{label{i}}}")).collect();
                                let r = enhancer::compose_request(&cfg, &labels, p, seed);
                                let l = enhancer::label_request("X".into(), p, seed);
                                push(
                                    id,
                                    "compose",
                                    seed,
                                    r,
                                    vec![],
                                    json!({
                                        "labels": imgs.iter().map(|i| json!({"image": i, "system_prompt": l.system_prompt, "prompt": l.prompt, "max_tokens": l.max_tokens})).collect::<Vec<_>>()
                                    }),
                                );
                            } else {
                                let labels: Vec<String> = (0..imgs.len())
                                    .map(|_| "a reference image the user provided".to_string())
                                    .collect();
                                push(
                                    id,
                                    "compose",
                                    seed,
                                    enhancer::compose_request(&cfg, &labels, p, seed),
                                    vec![],
                                    json!({}),
                                );
                            }
                        }
                    }
                    "area" => {
                        let img = imaging::load_image(&src.join("woman.png")).unwrap();
                        for (id, x0, y0, x1, y1, action, words) in AREAS {
                            let m = GrayImage::from_fn(
                                img.pixels.width(),
                                img.pixels.height(),
                                |x, y| {
                                    Luma([if (*x0..*x1).contains(&x) && (*y0..*y1).contains(&y) {
                                        255
                                    } else {
                                        0
                                    }])
                                },
                            );
                            let req = GenerationRequest {
                                prompt: words.to_string(),
                                mode: Mode::Inpaint,
                                mask: Some("m".into()),
                                inpaint_action: *action,
                                quality: Quality::Fast,
                                preserve_dimensions: true,
                                ..Default::default()
                            };
                            let info = (
                                Size::new(m.width(), m.height()),
                                imaging::mask_bbox(&m, 16),
                                imaging::mask_coverage(&m, 16),
                            );
                            let p = plan(
                                &req,
                                &engine::plan_inputs(
                                    &cfg,
                                    vec![img.size()],
                                    Some(info),
                                    Some(24576),
                                ),
                                &rs,
                            )
                            .unwrap();
                            let j = pipeline::prepare(
                                &p,
                                words,
                                1,
                                std::slice::from_ref(&img),
                                Some(&m),
                                &Default::default(),
                            )
                            .unwrap();
                            let v = j.enhancer.expect("a painted area has a view");
                            let pipeline::EnhancerKind::Area {
                                action,
                                color,
                                plain,
                            } = &v.kind
                            else {
                                unreachable!()
                            };
                            let name = view(&out, &format!("{profile}-{id}"), &v.image);
                            push(
                                id,
                                "area",
                                seed,
                                enhancer::area_request(
                                    &cfg,
                                    *action,
                                    color,
                                    words,
                                    "X".into(),
                                    seed,
                                    *plain,
                                ),
                                vec![name],
                                json!({}),
                            );
                        }
                    }
                    "expand" => {
                        for (id, file, left, right, words) in EXPANDS {
                            let img = imaging::load_image(&src.join(file)).unwrap();
                            let req = GenerationRequest {
                                prompt: words.to_string(),
                                mode: Mode::Outpaint,
                                outpaint: Some(OutpaintSpec {
                                    left: *left,
                                    right: *right,
                                    top: 0.0,
                                    bottom: 0.0,
                                    units: ExpansionUnits::Percent,
                                }),
                                quality: Quality::Fast,
                                ..Default::default()
                            };
                            let p = plan(
                                &req,
                                &engine::plan_inputs(&cfg, vec![img.size()], None, Some(24576)),
                                &rs,
                            )
                            .unwrap();
                            let j = pipeline::prepare(
                                &p,
                                words,
                                1,
                                std::slice::from_ref(&img),
                                None,
                                &Default::default(),
                            )
                            .unwrap();
                            let v = j.enhancer.expect("Expand has a view");
                            let pipeline::EnhancerKind::Expand { sides } = &v.kind else {
                                unreachable!()
                            };
                            let name = view(&out, &format!("{profile}-{id}"), &v.image);
                            push(
                                id,
                                "expand",
                                seed,
                                enhancer::expand_request(&cfg, sides, words, "X".into(), seed),
                                vec![name],
                                json!({}),
                            );
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    let _ = PromptKind::ALL;
    std::fs::write(
        out.join("cases.json"),
        serde_json::to_string_pretty(&cases).unwrap(),
    )
    .unwrap();
    println!("{} cases", cases.len());
}

fn view(out: &Path, name: &str, b64: &str) -> String {
    let file = format!("view-{name}.png");
    std::fs::write(out.join(&file), sdcpp::b64_decode(b64).unwrap()).unwrap();
    file
}
