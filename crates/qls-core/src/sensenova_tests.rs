//! Fork: SenseNova U1.6 as a selectable model. One GGUF holds the whole model (no text encoder,
//! VAE or vision projector of its own), text to image only, run with its 8-step LoRA merged into the
//! 8-bit file at install (8 steps without CFG).

use crate::catalog;
use crate::config::{AppConfig, GpuBackend, ModelProfile, RecommendedSettings, TextEncoderPlacement, OFFICIAL_PROFILE_ID, SENSENOVA_PROFILE_ID, SENSENOVA_U16};
use crate::geometry::Size;
use crate::planner::{plan, GenerationRequest, PlanInputs, ResolvedMode};

fn sensenova_cfg(dir: &std::path::Path, preset: &str) -> AppConfig {
    let mut c = AppConfig { sdcpp_dir: dir.to_path_buf(), gpu_backend: GpuBackend::Cuda, ..Default::default() };
    c.apply_preset(catalog::preset(preset).unwrap());
    c.use_extra_catalog(SENSENOVA_PROFILE_ID);
    c
}

#[test]
fn sensenova_is_one_file() {
    let dir = tempfile::tempdir().unwrap();
    let c = sensenova_cfg(dir.path(), "24gb");
    let p = c.profile();
    assert_eq!((p.id.as_str(), p.model.as_str()), (SENSENOVA_PROFILE_ID, SENSENOVA_U16));
    assert!(p.from_catalog() && !p.is_official() && !p.is_qwen() && p.all_in_one());
    assert_eq!(p.diffusion_model, catalog::join_rel(dir.path(), catalog::SENSENOVA_8STEP_DEST));
    assert_eq!((p.vision_projector.as_ref(), p.tokenizer.as_ref()), (None, None));
    assert_eq!(p.files().iter().map(|(l, _, _)| *l).collect::<Vec<_>>(), ["Diffusion model"]);
    assert!(!p.installed());
    std::fs::create_dir_all(p.diffusion_model.parent().unwrap()).unwrap();
    std::fs::write(&p.diffusion_model, b"x").unwrap();
    assert!(p.installed(), "the GGUF is all it needs");
    // The other profiles keep their VAE and text encoder.
    assert!(!ModelProfile::default().all_in_one());

    let path = dir.path().join("config.json");
    c.save_to(&path).unwrap();
    let back = AppConfig::load_from(&path);
    assert_eq!(back.active_profile, SENSENOVA_PROFILE_ID);
    assert!(back.profile().all_in_one());
}

#[test]
fn sensenova_is_the_same_merged_file_on_every_card() {
    let dir = tempfile::tempdir().unwrap();
    let merged = catalog::join_rel(dir.path(), catalog::SENSENOVA_8STEP_DEST);
    for preset in ["8gb", "12gb", "16gb", "24gb", "32gb"] {
        assert_eq!(sensenova_cfg(dir.path(), preset).profile().diffusion_model, merged, "{preset}");
    }
    for d in catalog::SENSENOVA_DOWNLOADS {
        assert_eq!(d.sha256.len(), 64, "{} is pinned", d.id);
        assert!(d.url.starts_with("https://huggingface.co/sensenova/") && d.url.contains("/resolve/") && d.size > 0 && d.dest.starts_with("models/sensenova/"), "{}", d.id);
    }
}

#[test]
fn sensenova_downloads_the_pieces_of_its_merged_model() {
    let dir = tempfile::tempdir().unwrap();
    let c = sensenova_cfg(dir.path(), "24gb");
    let ids = |c: &AppConfig| catalog::profile_model_downloads(c.profile()).iter().map(|d| d.id).collect::<Vec<_>>();
    assert_eq!(ids(&c), ["sensenova_u16_q8_0", "sensenova_u16_8step_lora"]);
    let all: Vec<&str> = catalog::downloads_for_profile(c.profile(), GpuBackend::Cuda).iter().map(|d| d.id).collect();
    assert!(all.ends_with(&["sensenova_u16_q8_0", "sensenova_u16_8step_lora"]), "{all:?}");
    // Once merged, nothing more.
    let m = &c.profile().diffusion_model;
    std::fs::create_dir_all(m.parent().unwrap()).unwrap();
    std::fs::write(m, b"x").unwrap();
    assert!(ids(&c).is_empty());
}

#[test]
fn a_failed_merge_leaves_the_downloads() {
    let dir = tempfile::tempdir().unwrap();
    let (base, lora) = (catalog::SENSENOVA_Q8_0.path(dir.path()), catalog::SENSENOVA_8STEP_LORA.path(dir.path()));
    std::fs::create_dir_all(base.parent().unwrap()).unwrap();
    std::fs::write(&base, b"not a gguf").unwrap();
    std::fs::write(&lora, b"not a lora").unwrap();
    if catalog::merge_sensenova(dir.path(), &|_, _| {}).is_ok() {
        panic!("merged garbage");
    }
    assert!(base.exists() && lora.exists() && !catalog::join_rel(dir.path(), catalog::SENSENOVA_8STEP_DEST).exists());
}

#[test]
fn sensenova_starts_without_vae_or_text_encoder() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = sensenova_cfg(dir.path(), "24gb");
    c.prefix_cache_type = "q8_0".into();
    let a = crate::process::build_server_args(&c, c.profile());
    let s = a.join(" ");
    assert!(s.contains(&format!("--model {}", catalog::join_rel(dir.path(), catalog::SENSENOVA_8STEP_DEST).display())), "{s}");
    for flag in ["--diffusion-model", "--vae", "--llm", "--llm_vision", "--tokenizer"] {
        assert!(!a.iter().any(|x| x == flag), "{flag} in {s}");
    }
    assert!(!s.contains("qwen_image_2_1_prefix_cache"), "{s}");
    // The preset keeps a text encoder in RAM; with none, auto-fit places the one model instead.
    assert_eq!(c.text_encoder_placement, TextEncoderPlacement::Ram);
    assert!(s.contains("--auto-fit on") && !s.contains("te=cpu"), "{s}");
    // The Qwen files still get theirs.
    c.use_official();
    let q = crate::process::build_server_args(&c, c.profile());
    assert!(q.iter().any(|x| x == "--diffusion-model") && q.iter().any(|x| x == "--vae") && q.iter().any(|x| x == "--llm") && q.iter().any(|x| x == "te=cpu"));
}

#[test]
fn sensenova_never_runs_on_the_mac_engine() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = sensenova_cfg(dir.path(), "24gb");
    c.gpu_backend = GpuBackend::Metal;
    c.mac_engine = true;
    assert!(!c.uses_mac_engine());
}

#[test]
fn sensenova_plans_8_steps_without_cfg_at_about_4_mp() {
    let rec = RecommendedSettings::sensenova_u16();
    let r = GenerationRequest { prompt: "a poster of a lighthouse".into(), ..Default::default() };
    let p = plan(&r, &PlanInputs { vram_total_mib: Some(24 * 1024), ..Default::default() }, &rec).unwrap();
    assert_eq!(p.mode, ResolvedMode::Generate);
    assert_eq!((p.steps, p.cfg), (8, 1.0));
    assert!(p.custom_sigmas.is_empty(), "the server's SenseNova schedule (shift 3)");
    assert!(p.working.is_aligned(32), "{:?}", p.working);
    // No edits of a photo.
    let edit = GenerationRequest { prompt: "make it winter".into(), preserve_dimensions: true, ..Default::default() };
    assert!(plan(&edit, &PlanInputs { image_sizes: vec![Size::new(800, 600)], vram_total_mib: Some(24 * 1024), ..Default::default() }, &rec).is_err());
}

#[test]
fn sensenova_borrows_a_prompt_writer() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = sensenova_cfg(dir.path(), "24gb");
    assert!(!c.profile().writes_prompts());
    assert!(c.prompt_writer().is_none(), "nothing installed");
    let official = c.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID).unwrap().clone();
    for (_, f, _) in official.files() {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, b"x").unwrap();
    }
    assert_eq!(c.prompt_writer().map(|p| p.id.as_str()), Some(OFFICIAL_PROFILE_ID));
    assert_eq!(crate::enhancer::model_prompt(SENSENOVA_U16, crate::enhancer::PromptKind::New), Some(crate::enhancer::SENSENOVA_T2I_PROMPT));
    c.use_official();
    assert!(c.prompt_writer().is_none(), "Qwen writes its own");
}

#[test]
fn sensenova_profile_capabilities_are_text_to_image() {
    let dir = tempfile::tempdir().unwrap();
    let c = sensenova_cfg(dir.path(), "24gb");
    let cap = &c.profile().capabilities;
    assert!(cap.text_to_image && !cap.edit && !cap.multi_reference && !cap.inpaint && !cap.outpaint && !cap.alpha);
}
