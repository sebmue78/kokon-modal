//! Fork: MiniMax H3 (a video model) for still images: the engine makes 5 frames through vid_gen and the
//! first one is the image (`sdcpp::ImgGenRequest::as_video_still`). Experimental: not run by Kokon's team
//! (its licence excludes the EU, `config::MINIMAX_H3`), so these tests cover everything up to the engine.

use crate::catalog;
use crate::config::{AppConfig, GpuBackend, RecommendedSettings, TextEncoderPlacement, MINIMAX_H3, MINIMAX_H3_PROFILE_ID, OFFICIAL_PROFILE_ID};
use crate::geometry::Size;
use crate::planner::{plan, GenerationRequest, PlanInputs, ResolvedMode};

fn h3_cfg(dir: &std::path::Path, preset: &str) -> AppConfig {
    let mut c = AppConfig { sdcpp_dir: dir.to_path_buf(), gpu_backend: GpuBackend::Cuda, ..Default::default() };
    c.apply_preset(catalog::preset(preset).unwrap());
    c.use_extra_catalog(MINIMAX_H3_PROFILE_ID);
    c
}

#[test]
fn minimax_h3_profile_files() {
    let dir = tempfile::tempdir().unwrap();
    let c = h3_cfg(dir.path(), "24gb");
    let p = c.profile();
    assert_eq!((p.id.as_str(), p.model.as_str()), (MINIMAX_H3_PROFILE_ID, MINIMAX_H3));
    assert!(p.from_catalog() && !p.is_qwen() && !p.all_in_one() && p.renders_stills_from_video());
    assert_eq!(p.diffusion_model, catalog::MINIMAX_H3_Q4_K_M.path(dir.path()));
    assert_eq!(p.text_encoder, catalog::MINIMAX_H3_TEXT_ENCODER.path(dir.path()));
    assert_eq!(p.vae, catalog::MINIMAX_H3_VAE.path(dir.path()));
    assert!(p.display_name.contains("experimental"));
    assert!(!crate::config::ModelProfile::default().renders_stills_from_video());
    let path = dir.path().join("config.json");
    c.save_to(&path).unwrap();
    assert_eq!(AppConfig::load_from(&path).active_profile, MINIMAX_H3_PROFILE_ID);
}

#[test]
fn minimax_h3_downloads_are_pinned_with_the_turbo_lora() {
    for d in catalog::MINIMAX_H3_DOWNLOADS.iter().chain([&catalog::MINIMAX_H3_TURBO_LORA]) {
        assert_eq!(d.sha256.len(), 64, "{} is pinned", d.id);
        assert!(d.url.contains("/resolve/") && !d.url.contains("/resolve/main/") && d.size > 0 && d.dest.starts_with("models/minimax-h3/"), "{}", d.id);
    }
    let dir = tempfile::tempdir().unwrap();
    let c = h3_cfg(dir.path(), "16gb");
    let ids: Vec<&str> = catalog::profile_model_downloads(c.profile()).iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    let all: Vec<&str> = catalog::downloads_for_profile(c.profile(), GpuBackend::Cuda).iter().map(|d| d.id).collect();
    assert_eq!(all.last(), Some(&"minimax_h3_turbo_lora"), "{all:?}");
    assert!(catalog::MINIMAX_H3_LICENSE.starts_with("https://huggingface.co/MiniMaxAI/MiniMax-H3/"));
}

#[test]
fn minimax_h3_starts_with_auto_fit() {
    let dir = tempfile::tempdir().unwrap();
    let c = h3_cfg(dir.path(), "24gb");
    assert_eq!(c.text_encoder_placement, TextEncoderPlacement::Ram);
    let s = crate::process::build_server_args(&c, c.profile()).join(" ");
    assert!(s.contains("--diffusion-model ") && s.contains("--vae ") && s.contains("--llm "), "{s}");
    assert!(s.contains("--auto-fit on") && !s.contains("te=cpu") && !s.contains("--llm_vision"), "{s}");
}

#[test]
fn minimax_h3_plans_a_still_at_about_1_mp() {
    let rec = RecommendedSettings::minimax_h3();
    let r = GenerationRequest { prompt: "a lighthouse at dusk".into(), ..Default::default() };
    let p = plan(&r, &PlanInputs { vram_total_mib: Some(24 * 1024), ..Default::default() }, &rec).unwrap();
    assert_eq!(p.mode, ResolvedMode::Generate);
    assert_eq!((p.steps, p.cfg, p.sampler.as_str()), (20, 1.0, "res_multistep"));
    assert!(p.custom_sigmas.is_empty(), "the engine's schedule (flow shift 12)");
    assert!(p.working.is_aligned(32) && p.working.width.max(p.working.height) <= 2048, "{:?}", p.working);
    let edit = GenerationRequest { prompt: "make it winter".into(), preserve_dimensions: true, ..Default::default() };
    assert!(plan(&edit, &PlanInputs { image_sizes: vec![Size::new(800, 600)], vram_total_mib: Some(24 * 1024), ..Default::default() }, &rec).is_err());
}

#[test]
fn minimax_h3_borrows_a_prompt_writer() {
    let dir = tempfile::tempdir().unwrap();
    let c = h3_cfg(dir.path(), "24gb");
    assert!(!c.profile().writes_prompts());
    assert!(!c.uses_mac_engine());
    let official = c.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID).unwrap().clone();
    for (_, f, _) in official.files() {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, b"x").unwrap();
    }
    assert_eq!(c.prompt_writer().map(|p| p.id.as_str()), Some(OFFICIAL_PROFILE_ID));
    let own = crate::enhancer::model_prompt(MINIMAX_H3, crate::enhancer::PromptKind::New).unwrap();
    assert!(own.contains("integrated_multimodal_description: [Shot 1]") && own.contains("static"));
    assert_eq!(crate::config::model_name(MINIMAX_H3), "MiniMax H3");
}
