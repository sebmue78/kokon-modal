//! Fork: MiniMax H3 Image: Unsloth's GGUF, the MiniMax-H3 32B text encoder and its image VAE, 6 steps on its
//! distilled schedule without CFG. Experimental: not run by Kokon's team (its licence excludes the EU,
//! `config::MINIMAX_H3`), so these tests cover everything up to the engine.

use crate::catalog;
use crate::config::{AppConfig, GpuBackend, RecommendedSettings, MINIMAX_H3, MINIMAX_H3_IMAGE_SIGMAS, MINIMAX_H3_PROFILE_ID, OFFICIAL_PROFILE_ID};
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
    assert!(p.from_catalog() && !p.is_qwen() && !p.all_in_one());
    assert_eq!(p.diffusion_model, catalog::MINIMAX_H3_UD_Q4_K_XL.path(dir.path()));
    assert_eq!(p.text_encoder, catalog::MINIMAX_H3_TEXT_ENCODER.path(dir.path()));
    assert_eq!(p.vae, catalog::MINIMAX_H3_VAE.path(dir.path()));
    assert!(p.display_name.contains("UD-Q4_K_XL") && p.display_name.contains("experimental"), "{}", p.display_name);
    let path = dir.path().join("config.json");
    c.save_to(&path).unwrap();
    assert_eq!(AppConfig::load_from(&path).active_profile, MINIMAX_H3_PROFILE_ID);
}

#[test]
fn minimax_h3_files_follow_the_preset_and_are_pinned() {
    let q = |id: &str| catalog::minimax_h3_files(catalog::preset(id).unwrap()).id;
    assert_eq!([q("8gb"), q("16gb"), q("24gb")], ["minimax_h3_ud_q2_k_xl", "minimax_h3_ud_q3_k_xl", "minimax_h3_ud_q4_k_xl"]);
    for d in catalog::MINIMAX_H3_DOWNLOADS {
        assert_eq!(d.sha256.len(), 64, "{} is pinned", d.id);
        assert!(d.url.contains("/resolve/") && !d.url.contains("/resolve/main/") && d.size > 0 && d.dest.starts_with("models/minimax-h3-image/"), "{}", d.id);
    }
    let dir = tempfile::tempdir().unwrap();
    let c = h3_cfg(dir.path(), "16gb");
    let ids: Vec<&str> = catalog::profile_model_downloads(c.profile()).iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert!(ids.contains(&"minimax_h3_ud_q3_k_xl"));
    assert!(catalog::MINIMAX_H3_LICENSE.starts_with("https://huggingface.co/MiniMaxAI/MiniMax-H3-Image/"));
}

#[test]
fn minimax_h3_starts_like_the_other_dits() {
    let dir = tempfile::tempdir().unwrap();
    let c = h3_cfg(dir.path(), "24gb");
    let s = crate::process::build_server_args(&c, c.profile()).join(" ");
    assert!(s.contains("--diffusion-model ") && s.contains("--vae ") && s.contains("--llm "), "{s}");
    assert!(s.contains("te=cpu") && !s.contains("--llm_vision") && !s.contains("qwen_image_2_1_prefix_cache"), "{s}");
}

#[test]
fn minimax_h3_plans_its_6_step_schedule_at_4_mp_and_more() {
    let rec = RecommendedSettings::minimax_h3();
    let r = GenerationRequest { prompt: "a lighthouse at dusk".into(), ..Default::default() };
    let p = plan(&r, &PlanInputs { vram_total_mib: Some(24 * 1024), ..Default::default() }, &rec).unwrap();
    assert_eq!(p.mode, ResolvedMode::Generate);
    assert_eq!((p.steps, p.cfg, p.sampler.as_str()), (6, 1.0, "euler"));
    assert_eq!(p.custom_sigmas, MINIMAX_H3_IMAGE_SIGMAS.to_vec());
    assert!(p.working.is_aligned(32) && p.working.area() >= 2000 * 2000, "{:?}", p.working);
    // Other step counts (a LoRA's) leave the schedule to the server.
    let eight = RecommendedSettings { steps: 8, ..rec.clone() };
    assert!(plan(&r, &PlanInputs { vram_total_mib: Some(24 * 1024), ..Default::default() }, &eight).unwrap().custom_sigmas.is_empty());
    let edit = GenerationRequest { prompt: "make it winter".into(), preserve_dimensions: true, ..Default::default() };
    assert!(plan(&edit, &PlanInputs { image_sizes: vec![Size::new(800, 600)], vram_total_mib: Some(24 * 1024), ..Default::default() }, &rec).is_err());
}

#[test]
fn minimax_h3_never_tiles_its_decoder() {
    // Kokon's tiles gave its ViT decoder a 16-pixel grid (config::RecommendedSettings::vae_untiled).
    let rec = RecommendedSettings::minimax_h3();
    let r = GenerationRequest { prompt: "a street market at dusk".into(), advanced: crate::planner::AdvancedOptions { vae_tiling: Some(true), ..Default::default() }, ..Default::default() };
    for inputs in [
        PlanInputs { vram_total_mib: Some(24 * 1024), server_vae_tiling: true, sage_attention: true, ..Default::default() },
        PlanInputs { vram_total_mib: Some(24 * 1024), server_vae_tiling: true, vulkan: true, ..Default::default() },
        PlanInputs { vram_total_mib: Some(16 * 1024), metal: true, unified_memory: true, ..Default::default() },
    ] {
        let p = plan(&r, &inputs, &rec).unwrap();
        assert!(!p.vae_tiling, "{inputs:?}");
        let opts = crate::pipeline::BackendOptions { server_vae_tile_size: 768, ..Default::default() };
        let j = crate::pipeline::prepare(&p, &r.prompt, 1, &[], None, &opts).unwrap();
        assert!(j.request.vae_tiling_params.as_ref().is_some_and(|t| !t.enabled), "tiling sent off to a tiling server");
    }
    // The other models keep tiling as before.
    let qwen = plan(&r, &PlanInputs { vram_total_mib: Some(24 * 1024), vulkan: true, ..Default::default() }, &RecommendedSettings::default()).unwrap();
    assert!(qwen.vae_tiling);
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
    assert!(own.contains("The image is"));
    assert_eq!(crate::config::model_name(MINIMAX_H3), "MiniMax H3 Image");
}
