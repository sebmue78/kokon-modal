//! Fork: Ideogram 4.6 dev: new images and edits from reference images, with Qwen-Image 2.1's text
//! encoder and the FLUX.2 VAE (shared files) and the engine's default schedule.

use crate::catalog;
use crate::config::{AppConfig, GpuBackend, IDEOGRAM46, IDEOGRAM46_PROFILE_ID, OFFICIAL_PROFILE_ID};

fn ideo_cfg(dir: &std::path::Path, preset: &str) -> AppConfig {
    let mut c = AppConfig { sdcpp_dir: dir.to_path_buf(), gpu_backend: GpuBackend::Cuda, ..Default::default() };
    c.apply_preset(catalog::preset(preset).unwrap());
    c.use_extra_catalog(IDEOGRAM46_PROFILE_ID);
    c
}

#[test]
fn ideogram_shares_qwens_text_encoder_and_the_flux2_vae() {
    let dir = tempfile::tempdir().unwrap();
    let c = ideo_cfg(dir.path(), "24gb");
    let p = c.profile();
    assert_eq!((p.id.as_str(), p.model.as_str()), (IDEOGRAM46_PROFILE_ID, IDEOGRAM46));
    assert!(p.from_catalog() && !p.is_qwen());
    assert_eq!(p.diffusion_model, catalog::IDEOGRAM46_Q4_K_M.path(dir.path()));
    let qwen = c.profiles.iter().find(|q| q.id == OFFICIAL_PROFILE_ID).unwrap();
    assert_eq!(p.text_encoder, qwen.text_encoder);
    assert_eq!(p.vae, catalog::MOSS_VAE.path(dir.path()));
    assert_eq!(p.vision_projector, None);
    let r = &p.recommended_settings;
    assert_eq!((r.steps, r.cfg_scale, r.sampler.as_str(), r.align), (12, 1.0, "euler", 16));
    assert!(r.reference_edits && r.text_to_image && !r.turbo_sigmas && r.fixed_sigmas.is_empty());
    assert!(p.capabilities.edit && p.capabilities.multi_reference && !p.capabilities.alpha);
    assert_eq!(crate::config::model_name(IDEOGRAM46), "Ideogram 4.6 dev");
}

#[test]
fn ideogram_download_is_pinned() {
    for d in catalog::IDEOGRAM46_DOWNLOADS {
        assert_eq!(d.sha256.len(), 64, "{} is pinned", d.id);
        assert!(d.url.contains("/resolve/") && !d.url.contains("/resolve/main/") && d.size > 0 && d.dest.starts_with("models/ideogram-4.6/"));
    }
    let dir = tempfile::tempdir().unwrap();
    let c = ideo_cfg(dir.path(), "24gb");
    let ids: Vec<&str> = catalog::profile_model_downloads(c.profile()).iter().map(|d| d.id).collect();
    assert!(ids.contains(&"ideogram46_q4_k_m") && ids.contains(&"moss_vae"), "{ids:?}");
    assert_eq!(ids.len(), 3, "{ids:?}");
}

#[test]
fn ideogram_leaves_the_schedule_to_the_engine() {
    let dir = tempfile::tempdir().unwrap();
    let c = ideo_cfg(dir.path(), "24gb");
    let s = crate::process::build_server_args(&c, c.profile()).join(" ");
    assert!(s.contains("ideogram_4.6-Q4_K_M.gguf") && !s.contains("--mmproj"), "{s}");
}
