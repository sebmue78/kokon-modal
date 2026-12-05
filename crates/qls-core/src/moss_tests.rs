//! Fork: MOSS-Image SFT as a third, selectable model. Like Krea 2 it is text to image with plain
//! masked inpainting; unlike it, it is not distilled (20 steps at CFG 3, negative prompt used)
//! and needs an external tokenizer.

use crate::catalog;
use crate::config::{AppConfig, GpuBackend, MOSS_PROFILE_ID, ModelProfile, RecommendedSettings};
use crate::geometry::Size;
use crate::pipeline::{BackendOptions, prepare};
use crate::planner::{GenerationRequest, PlanInputs, ResolvedMode, plan};

fn moss_cfg(dir: &std::path::Path, preset: &str) -> AppConfig {
    let mut c = AppConfig { sdcpp_dir: dir.to_path_buf(), gpu_backend: GpuBackend::Cuda, ..Default::default() };
    c.apply_preset(catalog::preset(preset).unwrap());
    c.use_extra_catalog(MOSS_PROFILE_ID);
    c
}

#[test]
fn moss_profile_has_its_files_and_tokenizer() {
    let dir = tempfile::tempdir().unwrap();
    let c = moss_cfg(dir.path(), "24gb");
    let p = c.profile();
    assert_eq!(p.id, MOSS_PROFILE_ID);
    assert!(p.from_catalog() && !p.is_official() && !p.is_qwen() && !p.is_krea2());
    assert_eq!(p.diffusion_model, catalog::MOSS_SFT_Q8_0.path(dir.path()));
    assert_eq!(p.text_encoder, catalog::MOSS_TEXT_ENCODER_Q4_K_M.path(dir.path()));
    assert_eq!(p.vae, catalog::MOSS_VAE.path(dir.path()));
    assert_eq!(p.tokenizer, Some(catalog::MOSS_TOKENIZER.path(dir.path())));
    assert_eq!(p.vision_projector, None);
    assert!(p.files().iter().any(|(l, _, req)| l.starts_with("Tokenizer") && *req), "a missing tokenizer stops the start");

    let path = dir.path().join("config.json");
    c.save_to(&path).unwrap();
    let back = AppConfig::load_from(&path);
    assert_eq!(back.active_profile, MOSS_PROFILE_ID);
    assert_eq!(back.profiles.iter().filter(|p| p.id == MOSS_PROFILE_ID).count(), 1);
}

#[test]
fn moss_files_follow_the_preset() {
    let q = |id: &str| catalog::moss_files(catalog::preset(id).unwrap());
    assert_eq!(q("8gb").0.id, catalog::MOSS_SFT_Q4_K.id);
    assert_eq!(q("12gb").0.id, catalog::MOSS_SFT_Q4_K.id);
    assert_eq!(q("16gb").0.id, catalog::MOSS_SFT_Q8_0.id);
    assert_eq!(q("24gb").1.id, catalog::MOSS_TEXT_ENCODER_Q4_K_M.id);
    assert_eq!(q("32gb").1.id, catalog::MOSS_TEXT_ENCODER_Q8_0.id);
    for d in catalog::MOSS_DOWNLOADS {
        assert_eq!(d.sha256.len(), 64, "{} is pinned", d.id);
        assert!(d.url.starts_with("https://huggingface.co/") && d.size > 0 && d.dest.starts_with(catalog::MOSS_SUBDIR));
    }
}

#[test]
fn missing_moss_files_are_downloadable() {
    let dir = tempfile::tempdir().unwrap();
    let c = moss_cfg(dir.path(), "16gb");
    let ids: Vec<&str> = catalog::profile_model_downloads(c.profile()).iter().map(|d| d.id).collect();
    assert_eq!(ids, vec!["moss_sft_q8_0", "moss_vae", "moss_text_encoder_q4_k_m", "moss_tokenizer"]);
}

#[test]
fn moss_launch_args_pass_the_tokenizer() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = moss_cfg(dir.path(), "16gb");
    c.prefix_cache_type = "q8_0".into();
    let s = crate::process::build_server_args(&c, c.profile()).join(" ");
    assert!(s.contains(&format!("--tokenizer {}", catalog::MOSS_TOKENIZER.path(dir.path()).display())), "{s}");
    assert!(!s.contains("--llm_vision") && !s.contains("qwen_image_2_1_prefix_cache"), "{s}");
    // The Qwen files get no tokenizer argument.
    c.use_official();
    assert!(!crate::process::build_server_args(&c, c.profile()).iter().any(|a| a == "--tokenizer"));
}

#[test]
fn moss_never_runs_on_the_mac_engine() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = moss_cfg(dir.path(), "16gb");
    c.gpu_backend = GpuBackend::Metal;
    c.mac_engine = true;
    assert!(!c.uses_mac_engine());
}

#[test]
fn moss_plans_twenty_steps_with_cfg_and_negative_prompt() {
    let rec = RecommendedSettings::moss_image();
    let r = GenerationRequest { prompt: "a lighthouse at dusk".into(), negative_prompt: Some("blurry, text".into()), ..Default::default() };
    let p = plan(&r, &PlanInputs { vram_total_mib: Some(16 * 1024), ..Default::default() }, &rec).unwrap();
    assert_eq!(p.mode, ResolvedMode::Generate);
    assert_eq!((p.steps, p.cfg), (20, 3.0));
    assert!(p.custom_sigmas.is_empty(), "the server's MOSS schedule");
    assert!(p.working.is_aligned(16));
    assert!(!p.notes.iter().any(|n| n.contains("negative prompt")), "used with CFG: {:?}", p.notes);
    let j = prepare(&p, &r.prompt, 1, &[], None, &BackendOptions::default()).unwrap();
    assert_eq!(j.request.negative_prompt, "blurry, text");
    assert_eq!(j.request.sample_params.guidance.txt_cfg, 3.0);
    assert_eq!(j.request.sample_params.sample_steps, 20);
    // The time estimate counts the extra steps and the CFG pass.
    let turbo = plan(&r, &PlanInputs { vram_total_mib: Some(16 * 1024), ..Default::default() }, &RecommendedSettings::krea2_turbo()).unwrap();
    assert!(crate::planner::backend_seconds(&p, false) > crate::planner::backend_seconds(&turbo, false) * 2.0);
}

#[test]
fn moss_refuses_whole_photo_edits() {
    let rec = RecommendedSettings::moss_image();
    let r = GenerationRequest { prompt: "make it winter".into(), preserve_dimensions: true, ..Default::default() };
    let e = plan(&r, &PlanInputs { image_sizes: vec![Size::new(800, 600)], vram_total_mib: Some(16 * 1024), ..Default::default() }, &rec).unwrap_err();
    assert!(e.message.contains("text only"), "{}", e.message);
}

#[test]
fn old_profiles_without_a_tokenizer_still_load() {
    let json = r#"{"id":"qwen-image-2.1-user","displayName":"mine","diffusionModel":"/m/a.gguf","vae":"/m/v.safetensors","textEncoder":"/m/t.gguf"}"#;
    let p: ModelProfile = serde_json::from_str(json).unwrap();
    assert_eq!(p.tokenizer, None);
    assert_eq!(p.recommended_settings.cfg_scale, 1.0, "older settings keep Turbo's CFG");
}

/// Fork: Juggernaut Moss Turbo: KandooAI's GGUF with MOSS-Image's text encoder, tokenizer and VAE.
#[test]
fn juggernaut_shares_moss_files_and_borrows_a_prompt_writer() {
    use crate::config::{JUGGERNAUT_MOSS_TURBO, JUGGERNAUT_PROFILE_ID, OFFICIAL_PROFILE_ID};
    let dir = tempfile::tempdir().unwrap();
    let mut c = moss_cfg(dir.path(), "24gb");
    let moss = c.profile().clone();
    c.use_extra_catalog(JUGGERNAUT_PROFILE_ID);
    let p = c.profile().clone();
    assert_eq!((p.id.as_str(), p.model.as_str()), (JUGGERNAUT_PROFILE_ID, JUGGERNAUT_MOSS_TURBO));
    assert_eq!(p.diffusion_model, catalog::JUGGERNAUT_Q8_0.path(dir.path()));
    assert_eq!((&p.text_encoder, &p.vae, &p.tokenizer), (&moss.text_encoder, &moss.vae, &moss.tokenizer));
    assert_eq!(catalog::juggernaut_files(catalog::preset("8gb").unwrap()).id, catalog::JUGGERNAUT_Q4_0.id);
    let rec = &p.recommended_settings;
    assert_eq!((rec.steps, rec.cfg_scale, rec.simple_flow_shift, rec.text_to_image, rec.reference_edits), (6, 1.0, 5.0, true, false));
    // Its Qwen3.5 cannot write Prompt+ prompts: an installed model with Qwen3-VL does.
    assert!(!p.writes_prompts() && !moss.writes_prompts());
    assert!(c.prompt_writer().is_none(), "nothing installed");
    let official = c.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID).unwrap().clone();
    for (_, f, _) in official.files() {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, b"x").unwrap();
    }
    assert_eq!(c.prompt_writer().map(|p| p.id.as_str()), Some(OFFICIAL_PROFILE_ID));
    c.use_official();
    assert!(c.prompt_writer().is_none(), "Qwen writes its own");
}

/// Fork: Moss-Frame 1.0: the GGUF made from its INT8 download, with MOSS-Image's text encoder,
/// tokenizer and VAE; downloadable through the profile's missing files.
#[test]
fn moss_frame_shares_moss_files_and_is_made_from_its_int8_download() {
    use crate::config::{MOSS_FRAME, MOSS_FRAME_PROFILE_ID};
    let dir = tempfile::tempdir().unwrap();
    let mut c = moss_cfg(dir.path(), "12gb");
    let moss = c.profile().clone();
    c.use_extra_catalog(MOSS_FRAME_PROFILE_ID);
    let p = c.profile().clone();
    assert_eq!((p.id.as_str(), p.model.as_str()), (MOSS_FRAME_PROFILE_ID, MOSS_FRAME));
    assert_eq!(p.diffusion_model, catalog::MOSS_FRAME.path(dir.path()));
    assert_eq!((&p.text_encoder, &p.vae, &p.tokenizer), (&moss.text_encoder, &moss.vae, &moss.tokenizer));
    let rec = &p.recommended_settings;
    assert_eq!((rec.steps, rec.cfg_scale, rec.simple_flow_shift, rec.sampler.as_str(), rec.text_to_image), (4, 1.0, 0.0, "euler", true));
    assert_eq!(rec.area_quality, 1536 * 1536);
    assert!(!p.writes_prompts());
    // The GGUF is what the profile needs; the download behind it is the INT8 file, deleted after.
    let d = catalog::profile_model_downloads(&p).into_iter().find(|d| d.id == catalog::MOSS_FRAME.id).unwrap();
    assert_eq!(d.converted_from(), Some("moss-frame-v1.0-int8-4step.safetensors"));
    assert!(d.url.contains("/resolve/405304c71b10c31780dd1a35840d37f939a8982a/"), "pinned to a revision");
    assert_eq!(d.download_path(dir.path()).parent(), p.diffusion_model.parent());
    assert!(catalog::JUGGERNAUT_Q8_0.converted_from().is_none());
}
