//! Persistent configuration and model profiles. Stored as JSON in
//! `%APPDATA%\Kokon Modal\config.json`; every field has a default so older or
//! partial files keep loading.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};

/// Fork: Kokon Modal is its own app next to Kokon (the original, github.com/GabrieleLozupone/kokon):
/// its own folders and ports, so both can be installed and run at the same time.
pub const APP_NAME: &str = "Kokon Modal";
/// Kokon renamed its folders from Qwen Local Studio's; Kokon Modal never had other names, and it
/// must never move Kokon's folders, so "legacy" is its own name (nothing to migrate).
const LEGACY_CONFIG_DIR: &str = APP_NAME;
const LEGACY_DATA_DIR: &str = DATA_DIR_NAME;
/// Distinct from the installer's program folder `%LOCALAPPDATA%\Kokon Modal`, so uninstalling
/// never touches the gallery or the models.
pub const DATA_DIR_NAME: &str = "KokonModalData";
/// Kokon uses 39150-39152; Kokon Modal 39160-39162, so neither talks to the other's servers.
pub const DEFAULT_SERVER_PORT: u16 = 39160;
pub const DEFAULT_SERVICE_PORT: u16 = 39161;
/// Port for access from other devices (`remote_access`); the token API stays on loopback.
pub const DEFAULT_REMOTE_PORT: u16 = 39162;
/// Schema 8 (2026-10-12): the upscalers folder setting is gone (always `<sdcpp>/models/upscalers`)
/// and ESRGAN tile sizes reset to automatic.
/// Schema 9 (2026-10-16, #14): profiles record their model and source; model paths edited by
/// hand on the official profile move to a profile of the user's own files.
/// Schema 10 (2026-10-19): the 8 GB preset's VRAM reserve 1 -> 1.5 GiB (unless set by hand).
const SCHEMA_VERSION: u32 = 11;
/// `upscaler_model` value for a plain Lanczos resize (no model).
pub const LANCZOS: &str = "lanczos";
/// Upscalers offered in Settings: (file stem, label). Superscale-SP is a setup download, MoSR is
/// bundled with the app, UltraSharp is an optional download (`catalog::UPSCALER_DOWNLOADS`).
pub const UPSCALER_CHOICES: &[(&str, &str)] = &[
    ("4x_NMKD-Superscale-SP_178000_G", "Superscale-SP"),
    (crate::catalog::UPSCALER_NAME, "MoSR (experimental)"),
    ("4x-UltraSharp", "UltraSharp"),
    (LANCZOS, "Lanczos (plain resize)"),
];
/// Default model (user choice, 2026-10-12, after MoSR drew a grid on clean renders): Superscale-SP
/// on PCs, Lanczos on Macs, where ESRGAN takes minutes (1024² to 2048² on an M2 Pro: Superscale-SP
/// 5 min 45 s, Lanczos 1 s).
pub const DEFAULT_UPSCALER: &str = if cfg!(target_os = "macos") { LANCZOS } else { UPSCALER_CHOICES[0].0 };
/// Extensions sd-server accepts for model-backed upscalers (common.cpp, commit 3f8527a).
pub const UPSCALER_EXTENSIONS: &[&str] = &["pth", "safetensors", "gguf", "pt"];
/// Profile id of the official Qwen-Image 2.1 weights (the default since schema 5).
pub const OFFICIAL_PROFILE_ID: &str = "qwen-image-2.1";
/// Profile id of Qwen-Image 2.1 files the user already had (#14): one per model.
pub const USER_PROFILE_ID: &str = "qwen-image-2.1-user";
/// The model a profile's files are (`ModelProfile::model`).
pub const QWEN_IMAGE_21: &str = "qwen-image-2.1";
/// Krea 2 Turbo (krea/Krea-2-Turbo, Krea 2 Community License): a 12.9B text-to-image DiT with
/// Qwen3-VL 4B as text encoder and the Wan 2.1 VAE, supported by stable-diffusion.cpp since
/// master-721 (leejet/stable-diffusion.cpp#1705). Text to image only: it has no reference-image
/// editing, so brushed edits and Expand run as plain masked inpainting.
pub const KREA2_TURBO: &str = "krea-2-turbo";
/// Profile id of the Krea 2 Turbo files from the catalog (always listed, downloaded on demand).
pub const KREA2_PROFILE_ID: &str = "krea-2-turbo";
/// MOSS-Image SFT (OpenMOSS-Team/MOSS-Image-SFT, Apache-2.0): a 5B text-to-image DiT with
/// Qwen3.5 9B as text encoder (plus its own `tokenizer.json`) and the FLUX.2 VAE, supported by
/// stable-diffusion.cpp (docs/moss_image.md). Not distilled: 20 steps at CFG 3. Text to image
/// only, like Krea 2.
pub const MOSS_IMAGE_SFT: &str = "moss-image-sft";
/// Profile id of the MOSS-Image SFT files from the catalog (always listed, downloaded on demand).
pub const MOSS_PROFILE_ID: &str = "moss-image-sft";
/// Fork: Juggernaut Moss Turbo (Kandoo/Juggernaut-Moss-Turbo-Beta, Apache-2.0): KandooAI's fine-tune
/// of MOSS-Image Base (photography and film stills) with his DMD2 Turbo LoRA merged, 6 steps without
/// CFG, euler_ancestral with the simple schedule at shift 5 (`RecommendedSettings::simple_flow_shift`).
/// MOSS-Image's text encoder, tokenizer and VAE; text to image only, like MOSS-Image. Its own model id
/// (its LoRAs and Prompt+ instructions are not MOSS-Image SFT's).
pub const JUGGERNAUT_MOSS_TURBO: &str = "juggernaut-moss-turbo";
pub const JUGGERNAUT_PROFILE_ID: &str = "juggernaut-moss-turbo";
/// Fork: Moss-Frame 1.0 (JCMODEL/Moss-Frame; its author allows free use): a fine-tune of MOSS-Image SFT
/// for photography, anime and painting styles, distilled to 4 steps without CFG (Euler, simple schedule).
/// Published only as a ComfyUI INT8 file, which Kokon turns into a GGUF after the download
/// (`catalog::MOSS_FRAME`, int8_gguf.rs). MOSS-Image's text encoder, tokenizer and VAE; text to image only.
pub const MOSS_FRAME: &str = "moss-frame";
pub const MOSS_FRAME_PROFILE_ID: &str = "moss-frame";
/// Fork: Layer+ (layers_plus.rs): Ming-Image-0.2-Design-Layer, a tool the Layers lab starts on its
/// own (`ModelProfile::ming_layer`), not a model of the model list.
pub const MING_LAYER: &str = "ming-image-0.2-design-layer";
pub const MING_LAYER_PROFILE_ID: &str = "ming-layer";
/// FLUX.3 Image Klein (black-forest-labs/flux-3-image-klein, FLUX Kommunity License: non-commercial,
/// with a commercial-output exception for qualifying users): a 5.6B distilled DiT for text to image,
/// edits and multi-reference compositions (up to 10 references, passed to the DiT as latents), with
/// Qwen3-VL 4B as text encoder (Krea 2's file) and the FLUX.2 VAE (MOSS-Image's file). 16 steps, no CFG.
pub const FLUX3_KLEIN: &str = "flux-3-image-klein";
/// Profile id of the FLUX.3 Image Klein files from the catalog (always listed, downloaded on demand).
/// Fork: Qwen-Image 2.1 Turbo in full 16-bit precision (`ModelProfile::qwen21_f16`). Its model is
/// Qwen-Image 2.1, so everything Qwen's works with it (edits, Layout sketch, LoRAs).
pub const QWEN_F16_PROFILE_ID: &str = "qwen-image-2.1-turbo-f16";
/// Fork: Qwen-Image 2.1 Uncensored Omni (chatrlabs/Qwen-Image-2.1-Uncensored-Omni-Quantized, Qwen
/// Research License: non-commercial): Qwen-Image 2.1 (the full model, not Turbo) with chatrlabs'
/// adapter merged at strength 1, for text to image and edits. 35 steps at CFG 5 on its own; with
/// chatrlabs' Turbo LoRA 8 steps without CFG (`catalog::OMNI_TURBO_LORA`, set up with the model).
/// Qwen-Image 2.1's text encoder, vision projector and VAE. Its own model id, so the Turbo LoRA is
/// never offered for Qwen-Image 2.1 Turbo; everything else Qwen's works the same (`is_qwen`).
pub const QWEN_OMNI: &str = "qwen-image-2.1-omni";
pub const OMNI_PROFILE_ID: &str = "qwen-image-2.1-omni";
pub const FLUX3_PROFILE_ID: &str = "flux-3-image-klein";
/// Fibo 2.0 Dev (briaai/Fibo-2.0-dev, CC BY-NC 4.0: non-commercial): an 8B DiT for text to image
/// and edits with references (seen by its Qwen3-VL 4B text encoder too), 20 steps at CFG 5. Shares
/// the 4B text encoder, its vision projector and the FLUX.2 VAE with FLUX.3 Image Klein.
pub const FIBO2_DEV: &str = "fibo-2.0-dev";
/// Fibo 2.0 Edit Turbo (briaai/Fibo-2.0-edit-turbo, CC BY-NC 4.0): Fibo distilled for edits only,
/// 4 steps without CFG. It needs at least one input image.
pub const FIBO2_EDIT: &str = "fibo-2.0-edit-turbo";
/// Profile ids of the Fibo 2.0 files from the catalog (always listed, downloaded on demand).
pub const FIBO2_DEV_PROFILE_ID: &str = "fibo-2.0-dev";
pub const FIBO2_EDIT_PROFILE_ID: &str = "fibo-2.0-edit-turbo";
/// Fork: SenseNova U1.6 8B MoT (sensenova/SenseNova-U1.6-8B-MoT, Apache-2.0): one model that
/// understands and makes images, diffusing directly in RGB pixels, so it needs no separate text
/// encoder or VAE (one GGUF holds everything; `ModelProfile::all_in_one`). stable-diffusion.cpp runs
/// its text-to-image path (docs/sensenova_u1.md); edits are not implemented there. 50 steps at CFG 4:
/// its 8-step LoRA does not work in the engine (`catalog::sensenova_files`).
pub const SENSENOVA_U16: &str = "sensenova-u1.6";
pub const SENSENOVA_PROFILE_ID: &str = "sensenova-u1.6";
/// Fork: MiniMax H3 Image (MiniMaxAI/MiniMax-H3-Image), MiniMax's image model, distilled to 6 steps without
/// CFG: Unsloth's GGUF of the pruned model, the MiniMax-H3 Qwen3-VL 32B text encoder and its image VAE
/// (`catalog::MINIMAX_H3_DOWNLOADS`; engine support since sd.cpp #2324). Text to image for now (its edits
/// name images `<Picture N>`). Experimental and untested by Kokon's team: MiniMax's licence excludes the EU,
/// the UK, South Korea and the USA, and the app says so before the download (nothing is blocked: users
/// check the terms themselves).
pub const MINIMAX_H3: &str = "minimax-h3-image";
pub const MINIMAX_H3_PROFILE_ID: &str = "minimax-h3-image";
/// sd.cpp's `minimax-h3-image` sigma preset (examples/common/common.cpp): MiniMax's 6-step schedule.
pub const MINIMAX_H3_IMAGE_SIGMAS: [f32; 7] = [1.0, 0.967_523_7, 0.887_548_5, 0.75, 0.532_773_9, 0.232_008_87, 0.0];
/// Fork: Ideogram 4.6 dev (ideogram-ai/Ideogram-4.6-dev, Ideogram 4.6 Non-Commercial licence): Ideogram's
/// image model, strong at text and posters, for new images and edits with one or more reference images
/// (engine support since sd.cpp #2565). leejet's GGUF, Qwen-Image 2.1's Qwen3-VL 8B text encoder and the
/// FLUX.2 VAE (shared files). 12 steps at CFG 1, Euler with the engine's logit-normal schedule (its default
/// for the model, so Kokon sends no scheduler).
pub const IDEOGRAM46: &str = "ideogram-4.6-dev";
pub const IDEOGRAM46_PROFILE_ID: &str = "ideogram-4.6-dev";
/// Models from the catalog besides Qwen-Image 2.1, in the order Settings lists them.
pub const EXTRA_CATALOG_PROFILES: &[&str] = &[QWEN_F16_PROFILE_ID, OMNI_PROFILE_ID, FLUX3_PROFILE_ID, IDEOGRAM46_PROFILE_ID, FIBO2_DEV_PROFILE_ID, FIBO2_EDIT_PROFILE_ID, KREA2_PROFILE_ID, MOSS_PROFILE_ID, JUGGERNAUT_PROFILE_ID, MOSS_FRAME_PROFILE_ID, SENSENOVA_PROFILE_ID, MINIMAX_H3_PROFILE_ID];

/// Where the text encoder's weights live. Compute always runs on the selected GPU except
/// for `Cpu`, which also computes on the CPU (slow for image editing, measured ~35×).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextEncoderPlacement {
    /// Weights in system RAM, compute on GPU (`--params-backend te=cpu`). Recommended.
    #[default]
    Ram,
    /// Weights and compute on GPU (fastest prompt encoding, slower sampling on 16 GB).
    Gpu,
    /// Weights and compute on CPU (`--backend te=cpu`). Lowest VRAM, slow editing.
    Cpu,
    /// Let stable-diffusion.cpp's auto-fit decide.
    Auto,
    /// Every model's weights reloaded from disk when needed (`--params-backend disk`).
    /// Least memory, slower; for Macs with 16 GB of unified memory.
    Disk,
}

/// Which stable-diffusion.cpp build runs the model. Each build lives in its own folder, so
/// Folder of Kokon's Mac engine, in the stable-diffusion.cpp folder (beside `engine-metal`), and its executable
/// (the engine's kernels and resources are the `KokonEngineMac_KokonEngine.bundle` next to it).
pub const MAC_ENGINE_DIR: &str = "engine-mac";
pub const MAC_ENGINE_EXE: &str = "kokon-engine-mac";

/// switching back and forth needs no re-download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuBackend {
    /// NVIDIA (CUDA 12 build). The verified path.
    Cuda,
    /// AMD, Intel and NVIDIA through Vulkan. Works on NVIDIA; AMD/Intel unverified.
    Vulkan,
    /// Apple Silicon (Metal build, macOS 15+). Beta.
    Metal,
}

impl Default for GpuBackend {
    /// The engine of this platform when nothing is configured.
    fn default() -> Self {
        if cfg!(target_os = "macos") { GpuBackend::Metal } else { GpuBackend::Cuda }
    }
}

impl GpuBackend {
    /// ggml device-name prefix (`cuda0`, `vulkan0`).
    pub fn device_prefix(self) -> &'static str {
        match self {
            GpuBackend::Cuda => "cuda",
            GpuBackend::Vulkan => "vulkan",
            // ggml registers the Mac GPU as "MTL0" (`--list-devices`, seen on an M2 Pro).
            GpuBackend::Metal => "mtl",
        }
    }

    /// Folder of this build, relative to the stable-diffusion.cpp folder ("" = the folder
    /// itself, where the CUDA build has always been).
    pub fn engine_subdir(self) -> &'static str {
        match self {
            GpuBackend::Cuda => "",
            GpuBackend::Vulkan => "engine-vulkan",
            GpuBackend::Metal => "engine-metal",
        }
    }

    /// Engine for a GPU vendor as reported by `diagnostics::query_gpus`.
    pub fn for_vendor(vendor: &str) -> Self {
        match vendor {
            "nvidia" => GpuBackend::Cuda,
            "apple" => GpuBackend::Metal,
            _ => GpuBackend::Vulkan,
        }
    }
}

/// Effort of the refine pass of older versions (two-pass generation, removed 2026-10-06;
/// Detailed upscale, removed 2026-10-09). Kept to read their gallery records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RefineMode {
    /// Kept for old configs; behaves like Fast.
    Off,
    /// Fewer refine steps + EasyCache.
    #[default]
    Fast,
    /// More refine steps, no cache.
    Best,
}

/// Per-model planning settings. Sampling is fixed by the model's distilled schedule at CFG 1:
/// Qwen-Image 2.1 Turbo's saved 8 sigmas (`planner::TURBO_SIGMAS`), or the server's own
/// schedule for models without saved sigmas (Krea 2 Turbo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecommendedSettings {
    pub sampler: String,
    /// Pixel area used by Auto resolution at each quality level.
    pub area_fast: u64,
    pub area_balanced: u64,
    pub area_quality: u64,
    pub align: u32,
    pub max_side: u32,
    pub max_references: u32,
    /// Denoising steps of every diffusion job.
    pub steps: u32,
    /// Send Qwen-Image 2.1 Turbo's saved schedule (`planner::TURBO_SIGMAS`); otherwise the
    /// server picks its schedule for the model (Krea 2: flow shift 1.15, its default).
    pub turbo_sigmas: bool,
    /// Fork: a schedule the model was distilled for, sent as is when the step count matches (MiniMax H3
    /// Image: sd.cpp's `minimax-h3-image` preset). Empty: the server's or the other options above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed_sigmas: Vec<f32>,
    /// Fork: Kokon never tiles the VAE decode (sends tiling off, whatever the card or setting). MiniMax H3
    /// Image's ViT decoder made a 16-pixel grid over the whole image when decoded in Kokon's tiles (1088×736
    /// on CUDA, 512 on Vulkan); untiled, with the engine's own split, the same seed and prompt came out
    /// clean (RTX 3090, Windows 11, 2048², 2026-12-03).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vae_untiled: bool,
    /// Fork: Qwen-Image 2.1's own schedule (resolution shift) without the 0.02 terminal stretch the
    /// server adds (`planner::qwen21_sigmas`): what speed LoRAs of the full model were distilled
    /// for (chatrlabs' Omni Turbo LoRA: Diffusers' default with `shift_terminal=None`). Set by
    /// `lora::sampling` when such a LoRA brings its own steps; never saved.
    #[serde(skip)]
    pub no_terminal_shift: bool,
    /// Fork: send ComfyUI's "simple" schedule of a flow model with this time shift
    /// (`planner::simple_flow_sigmas`) instead of the server's discrete one, whose last step lands
    /// near 0 and is lost at a few steps. 0: the server's schedule. Juggernaut Moss Turbo: 5.
    pub simple_flow_shift: f32,
    /// The model edits from reference images (`<image1>` prompts, Qwen-Image Edit style).
    /// Without it, brushed edits and Expand are plain masked inpainting and whole-image edits,
    /// combines and new images from references are not available.
    pub reference_edits: bool,
    /// Qwen-Image 2.1's prompt formats: brushed edits as an instruction with a marked guide image
    /// (`<image1>`/`<image2>`), and its RGBA wording for transparency. Fork: the other edit models
    /// (`reference_edits`: FLUX.3, Fibo 2.0) take brushed edits the same way, in their image naming;
    /// the rest (Krea 2, MOSS-Image) plain masked inpainting. Otherwise the prompt as written.
    pub qwen_prompts: bool,
    /// Prompt+ can show the input images to the text encoder. The engine turns the text encoder's
    /// vision part on only for some models (Qwen-Image 2.1, not FLUX.3 Image Klein or Krea 2): for
    /// the others Prompt+ rewrites edits from the words alone (`enhancer::EDIT_BLIND_SYSTEM_PROMPT`).
    pub prompt_vision: bool,
    /// The model makes new images from text alone (Fibo 2.0 Edit Turbo does not: it edits).
    pub text_to_image: bool,
    /// The model names its input images `<image_1>`, `<image_2>` (Fibo 2.0) instead of Kokon's
    /// `<image1>`: prompts are written in its form.
    pub underscore_image_tags: bool,
    /// Classifier-free guidance; 1 = off (distilled Turbo models). Above 1 the negative prompt
    /// is used.
    pub cfg_scale: f32,
    /// Fork: how the model is told about a Layout (`layout::LayoutStyle`).
    pub layout: crate::layout::LayoutStyle,
}

impl Default for RecommendedSettings {
    fn default() -> Self {
        // Official Qwen-Image 2.1 Turbo settings (Qwen/Qwen-Image-2.1-Turbo model card): its
        // saved 8-step schedule with flow-matching Euler, no CFG, native 2K buckets. The
        // presets differ only in size: ~1 MP, 1.5K and native 2K.
        Self {
            sampler: "euler".into(),
            area_fast: 1024 * 1024,
            area_balanced: 1536 * 1536,
            area_quality: 2048 * 2048,
            align: 32,
            max_side: 4096,
            max_references: 10,
            steps: 8,
            turbo_sigmas: true,
            fixed_sigmas: Vec::new(),
            vae_untiled: false,
            no_terminal_shift: false,
            simple_flow_shift: 0.0,
            reference_edits: true,
            qwen_prompts: true,
            prompt_vision: true,
            text_to_image: true,
            underscore_image_tags: false,
            cfg_scale: 1.0,
            layout: crate::layout::LayoutStyle::Sketch,
        }
    }
}

impl RecommendedSettings {
    /// Krea 2 Turbo (krea/Krea-2-Turbo README and sd.cpp's server defaults): 8 steps, CFG off
    /// (sd.cpp's cfg 1), Euler, mu 1.15 (the server's default flow shift for Krea 2), trained
    /// for ~1K to 2K outputs with sizes a multiple of 16. One input image at most: the source of
    /// a brushed edit or an Expand.
    pub fn krea2_turbo() -> Self {
        Self {
            sampler: "euler".into(),
            area_fast: 1024 * 1024,
            area_balanced: 1536 * 1536,
            area_quality: 2048 * 2048,
            align: 16,
            max_side: 2048,
            max_references: 1,
            steps: 8,
            turbo_sigmas: false,
            fixed_sigmas: Vec::new(),
            vae_untiled: false,
            no_terminal_shift: false,
            simple_flow_shift: 0.0,
            reference_edits: false,
            qwen_prompts: false,
            prompt_vision: false,
            text_to_image: true,
            underscore_image_tags: false,
            cfg_scale: 1.0,
            layout: crate::layout::LayoutStyle::Words,
        }
    }

    /// MOSS-Image SFT (sd.cpp's docs/moss_image.md and server defaults): 20 steps at CFG 3,
    /// Euler, the server's discrete schedule with time shift 5, sizes a multiple of 16, trained
    /// at ~1 MP. The larger tiers are not measured yet: 1.25K and 1.5K rather than Qwen's 2K.
    pub fn moss_image() -> Self {
        Self {
            sampler: "euler".into(),
            area_fast: 1024 * 1024,
            area_balanced: 1280 * 1280,
            area_quality: 1536 * 1536,
            align: 16,
            max_side: 2048,
            max_references: 1,
            steps: 20,
            turbo_sigmas: false,
            fixed_sigmas: Vec::new(),
            vae_untiled: false,
            no_terminal_shift: false,
            simple_flow_shift: 0.0,
            reference_edits: false,
            qwen_prompts: false,
            prompt_vision: false,
            text_to_image: true,
            underscore_image_tags: false,
            cfg_scale: 3.0,
            layout: crate::layout::LayoutStyle::Words,
        }
    }

    /// Fork: Juggernaut Moss Turbo (its model card and prompting guide): 6 steps (7 for busy scenes)
    /// without CFG, euler_ancestral with the simple schedule at shift 5, about 1.5 to 2.4 MP ("never go
    /// down to 1K"). Everything else is MOSS-Image's.
    pub fn juggernaut_moss_turbo() -> Self {
        Self {
            sampler: "euler_a".into(),
            area_fast: 1280 * 1280,
            area_balanced: 1408 * 1408,
            area_quality: 1536 * 1536,
            steps: 6,
            cfg_scale: 1.0,
            simple_flow_shift: 5.0,
            ..Self::moss_image()
        }
    }

    /// Fork: Moss-Frame 1.0 (its model card and ComfyUI workflow): 4 steps, CFG 1, Euler, the simple
    /// schedule, trained at ~1 MP. RTX 3090, its GGUF (2026-12-05): 4 s at 1024², 10 s at 1536², 20 s at
    /// 2048²; the server's schedule and the simple one at shift 3 and 5 gave near-identical images, so
    /// the server's (as MOSS-Image's). The quality tier stays at 1536²: the FLUX.2 VAE's tiled decode
    /// crashed once at 2048² (CUDA illegal memory access), also with MOSS-Image's other models' VAE.
    pub fn moss_frame() -> Self {
        Self { steps: 4, cfg_scale: 1.0, ..Self::moss_image() }
    }

    /// Fork: SenseNova U1.6 as its official pipeline runs it (sd.cpp's docs/sensenova_u1.md: 50 Euler
    /// steps, CFG 4, flow shift 3, the server's default for it), sizes a multiple of 32. Its default
    /// bucket is ~4 MP (2048x2048, 1760x2336); the engine notes lower sizes are outside its training
    /// buckets. RTX 3090, Q8_0 (2026-11-29): 219 s at 1760x2336, like SenseNova's showcase; 56 s at
    /// 1024² with visible artifacts, so the fast tier stays at 1536². Text to image only.
    pub fn sensenova_u16() -> Self {
        Self {
            sampler: "euler".into(),
            area_fast: 1536 * 1536,
            area_balanced: 1792 * 1792,
            area_quality: 2048 * 2048,
            align: 32,
            max_side: 2720,
            max_references: 0,
            steps: 50,
            turbo_sigmas: false,
            fixed_sigmas: Vec::new(),
            vae_untiled: false,
            no_terminal_shift: false,
            simple_flow_shift: 0.0,
            reference_edits: false,
            qwen_prompts: false,
            prompt_vision: false,
            text_to_image: true,
            underscore_image_tags: false,
            cfg_scale: 4.0,
            layout: crate::layout::LayoutStyle::Words,
        }
    }

    /// Fork: MiniMax H3 Image as sd.cpp's guide runs it (docs/models/minimax_h3_image.md): Euler, its 6-step
    /// distilled schedule (the `minimax-h3-image` sigma preset), CFG 1. MiniMax's model card: it works from
    /// about 4 MP to 20 MP, best near 16 MP, and its API renders smaller sizes at 4 MP at least; so the tiers
    /// are 4, 6.5 and 9 MP. Not measured by Kokon's team (licence, `MINIMAX_H3`). Sizes a multiple of 32.
    /// Text to image only.
    pub fn minimax_h3() -> Self {
        Self {
            sampler: "euler".into(),
            area_fast: 2048 * 2048,
            area_balanced: 2560 * 2560,
            area_quality: 3072 * 3072,
            max_side: 4096,
            steps: 6,
            fixed_sigmas: MINIMAX_H3_IMAGE_SIGMAS.to_vec(),
            vae_untiled: true,
            cfg_scale: 1.0,
            ..Self::sensenova_u16()
        }
    }

    /// Fork: Ideogram 4.6 dev (sd.cpp's docs/models/ideogram4.md and its server recipe ideogram4-6): 12 steps
    /// at CFG 1, Euler, the engine's logit-normal schedule, sizes a multiple of 16, about 1 MP. Edits take
    /// the photo and further images as references in the image model (not seen by the text encoder).
    /// Measured on an RTX 3090 (Windows 11, CUDA, 2026-12-10): a 1152×832 edit and a 1024² poster in about
    /// 25 s each with the Q4_K_M file, text spelled right. The larger tiers are not measured yet.
    /// A Layout reaches it as the sketch (reference image 1, like Qwen-Image 2.1): it takes references
    /// in the image model; not compared with the words on a test set yet.
    pub fn ideogram46() -> Self {
        Self { steps: 12, layout: crate::layout::LayoutStyle::Sketch, ..Self::flux3_klein() }
    }

    /// Fibo 2.0 Dev (sd.cpp's docs/fibo2.md and its server recipe fibo2-dev): 20 steps at CFG 5,
    /// Euler, sizes a multiple of 16, about 1 MP (its reference preset sizes inputs to ~1 MP); the
    /// larger tiers are not measured yet. References are seen by its text encoder too.
    pub fn fibo2_dev() -> Self {
        Self {
            sampler: "euler".into(),
            area_fast: 1024 * 1024,
            area_balanced: 1280 * 1280,
            area_quality: 1536 * 1536,
            align: 16,
            max_side: 2048,
            max_references: 10,
            steps: 20,
            turbo_sigmas: false,
            fixed_sigmas: Vec::new(),
            vae_untiled: false,
            no_terminal_shift: false,
            simple_flow_shift: 0.0,
            reference_edits: true,
            qwen_prompts: false,
            prompt_vision: true,
            text_to_image: true,
            underscore_image_tags: true,
            cfg_scale: 5.0,
            layout: crate::layout::LayoutStyle::Sketch,
        }
    }

    /// Fork: Qwen-Image 2.1 Uncensored Omni (its model card): the full Qwen-Image 2.1, 35 steps at
    /// CFG 5, Euler with the server's Qwen-Image 2.1 schedule (the same as Diffusers': resolution
    /// shift, 0.02 terminal). Everything else is Qwen-Image 2.1 Turbo's. Its Turbo LoRA brings
    /// 8 steps without CFG (`lora::sampling`).
    pub fn qwen21_omni() -> Self {
        Self { steps: 35, cfg_scale: 5.0, turbo_sigmas: false, ..Self::default() }
    }

    /// Fibo 2.0 Edit Turbo (sd.cpp's recipe fibo2-edit-turbo): edits only, 4 steps without CFG.
    pub fn fibo2_edit_turbo() -> Self {
        Self { steps: 4, cfg_scale: 1.0, text_to_image: false, layout: crate::layout::LayoutStyle::None, ..Self::fibo2_dev() }
    }

    /// FLUX.3 Image Klein (its model card and sd.cpp's docs/flux3.md): distilled, 16 steps, no
    /// guidance, Euler with the server's discrete schedule (time shift 6.93), sizes a multiple of
    /// 16, up to 10 reference images. The larger tiers are not measured yet: 1.25K and 1.5K.
    pub fn flux3_klein() -> Self {
        Self {
            sampler: "euler".into(),
            area_fast: 1024 * 1024,
            area_balanced: 1280 * 1280,
            area_quality: 1536 * 1536,
            align: 16,
            max_side: 2048,
            max_references: 10,
            steps: 16,
            turbo_sigmas: false,
            fixed_sigmas: Vec::new(),
            vae_untiled: false,
            no_terminal_shift: false,
            simple_flow_shift: 0.0,
            reference_edits: true,
            qwen_prompts: false,
            prompt_vision: false,
            text_to_image: true,
            underscore_image_tags: false,
            cfg_scale: 1.0,
            layout: crate::layout::LayoutStyle::Native,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileCapabilities {
    pub text_to_image: bool,
    pub edit: bool,
    pub multi_reference: bool,
    pub inpaint: bool,
    pub outpaint: bool,
    pub alpha: bool,
}

impl Default for ProfileCapabilities {
    fn default() -> Self {
        Self { text_to_image: true, edit: true, multi_reference: true, inpaint: true, outpaint: true, alpha: true }
    }
}

impl ProfileCapabilities {
    /// Krea 2 Turbo: text to image, and brushed edits and Expand as masked inpainting. No
    /// whole-image edits, combines or new images from references (no reference-image input), and
    /// no transparent output (that prompt format is Qwen-Image 2.1's).
    pub fn krea2_turbo() -> Self {
        Self { text_to_image: true, edit: false, multi_reference: false, inpaint: true, outpaint: true, alpha: false }
    }

    /// Fibo 2.0 Edit Turbo: edits, combines and brushed edits; no new images from text alone.
    pub fn fibo2_edit_turbo() -> Self {
        Self { text_to_image: false, alpha: false, ..Self::default() }
    }

    /// FLUX.3 Image Klein: everything Qwen-Image 2.1 does except transparent output.
    pub fn flux3_klein() -> Self {
        Self { alpha: false, ..Self::default() }
    }

    /// MOSS-Image: the same as Krea 2 (text to image, masked inpainting and Expand).
    pub fn moss_image() -> Self {
        Self::krea2_turbo()
    }

    /// Fork: SenseNova U1.6: text to image only. The engine implements no edits for it, and masked
    /// inpainting is not tested on its pixel-space model yet.
    pub fn text_to_image_only() -> Self {
        Self { text_to_image: true, edit: false, multi_reference: false, inpaint: false, outpaint: false, alpha: false }
    }
}

/// Where a profile's files come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileSource {
    /// Downloaded by Setup from the catalog, tested with Kokon. Paths follow the folder and preset.
    /// The official Qwen-Image 2.1 files ([`OFFICIAL_PROFILE_ID`]) and the Krea 2 Turbo files
    /// ([`KREA2_PROFILE_ID`]).
    Official,
    /// Files the user already had (any folder, any quantization), not tested by Kokon.
    User,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelProfile {
    pub id: String,
    pub display_name: String,
    /// The model these files are ([`QWEN_IMAGE_21`]).
    pub model: String,
    pub source: ProfileSource,
    /// Folder the user's files were found in (Setup searches it again when one has moved).
    pub scan_dir: Option<PathBuf>,
    pub diffusion_model: PathBuf,
    pub vae: PathBuf,
    pub text_encoder: PathBuf,
    pub vision_projector: Option<PathBuf>,
    /// External tokenizer (`--tokenizer`), for text encoders whose vocabulary the engine does
    /// not embed (MOSS-Image's Qwen3.5).
    pub tokenizer: Option<PathBuf>,
    /// Extra sd-server arguments specific to this model.
    pub backend_args: Vec<String>,
    pub recommended_settings: RecommendedSettings,
    pub capabilities: ProfileCapabilities,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self::official(&default_sdcpp_dir(), crate::catalog::preset(crate::catalog::DEFAULT_PRESET).unwrap())
    }
}

impl ModelProfile {
    /// The official weights a hardware preset downloads (GGUF of Qwen/Qwen-Image-2.1-Turbo,
    /// Qwen's own Qwen3-VL GGUF, the 2.1 VAE).
    pub fn official(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        use crate::catalog::{official_dit, official_vae, VISION_PROJECTOR};
        let diffusion = official_dit(preset, sdcpp_dir);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: OFFICIAL_PROFILE_ID.into(),
            display_name: format!("Qwen-Image 2.1 Turbo {quant} (official)"),
            model: QWEN_IMAGE_21.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: official_vae(sdcpp_dir).path(sdcpp_dir),
            text_encoder: preset.text_encoder.path(sdcpp_dir),
            vision_projector: Some(VISION_PROJECTOR.path(sdcpp_dir)),
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::default(),
            capabilities: ProfileCapabilities::default(),
        }
    }

    /// The Krea 2 Turbo files for a hardware preset (`catalog::krea2_files`): a GGUF of
    /// krea/Krea-2-Turbo, Qwen's Qwen3-VL 4B GGUF and the Wan 2.1 VAE. No vision projector:
    /// Krea 2 takes no reference images.
    pub fn krea2(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        let (diffusion, text_encoder) = crate::catalog::krea2_files(preset);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: KREA2_PROFILE_ID.into(),
            display_name: format!("Krea 2 Turbo {quant} (text to image)"),
            model: KREA2_TURBO.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: crate::catalog::KREA2_VAE.path(sdcpp_dir),
            text_encoder: text_encoder.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::krea2_turbo(),
            capabilities: ProfileCapabilities::krea2_turbo(),
        }
    }

    /// The MOSS-Image SFT files for a hardware preset (`catalog::moss_files`): leejet's GGUF of
    /// OpenMOSS-Team/MOSS-Image-SFT, Unsloth's Qwen3.5 9B GGUF, its `tokenizer.json` and the
    /// FLUX.2 VAE. No vision projector: MOSS-Image takes no reference images.
    pub fn moss(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        let (diffusion, text_encoder) = crate::catalog::moss_files(preset);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: MOSS_PROFILE_ID.into(),
            display_name: format!("MOSS-Image SFT {quant} (text to image)"),
            model: MOSS_IMAGE_SFT.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: crate::catalog::MOSS_VAE.path(sdcpp_dir),
            text_encoder: text_encoder.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: Some(crate::catalog::MOSS_TOKENIZER.path(sdcpp_dir)),
            backend_args: vec![],
            recommended_settings: RecommendedSettings::moss_image(),
            capabilities: ProfileCapabilities::moss_image(),
        }
    }

    /// Fork: Juggernaut Moss Turbo for a hardware preset (`catalog::juggernaut_files`): KandooAI's GGUF
    /// with MOSS-Image's text encoder, tokenizer and VAE (shared with MOSS-Image: only the image model
    /// is new when MOSS-Image is there).
    pub fn juggernaut_moss_turbo(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        let (_, text_encoder) = crate::catalog::moss_files(preset);
        let diffusion = crate::catalog::juggernaut_files(preset);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: JUGGERNAUT_PROFILE_ID.into(),
            display_name: format!("Juggernaut Moss Turbo {quant} (text to image)"),
            model: JUGGERNAUT_MOSS_TURBO.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: crate::catalog::MOSS_VAE.path(sdcpp_dir),
            text_encoder: text_encoder.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: Some(crate::catalog::MOSS_TOKENIZER.path(sdcpp_dir)),
            backend_args: vec![],
            recommended_settings: RecommendedSettings::juggernaut_moss_turbo(),
            capabilities: ProfileCapabilities::moss_image(),
        }
    }

    /// Fork: Moss-Frame 1.0: the GGUF Kokon makes from its INT8 download (one file for every preset:
    /// about 7.6 GB of VRAM at 1024² to 2048² with the text encoder in system RAM), with MOSS-Image's
    /// text encoder, tokenizer and VAE.
    pub fn moss_frame(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        let (_, text_encoder) = crate::catalog::moss_files(preset);
        Self {
            id: MOSS_FRAME_PROFILE_ID.into(),
            display_name: "Moss-Frame 1.0 Q8_0 (text to image)".into(),
            model: MOSS_FRAME.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: crate::catalog::MOSS_FRAME.path(sdcpp_dir),
            vae: crate::catalog::MOSS_VAE.path(sdcpp_dir),
            text_encoder: text_encoder.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: Some(crate::catalog::MOSS_TOKENIZER.path(sdcpp_dir)),
            backend_args: vec![],
            recommended_settings: RecommendedSettings::moss_frame(),
            capabilities: ProfileCapabilities::moss_image(),
        }
    }

    /// Fork: Layer+'s model (`catalog::MING_LAYER_DOWNLOADS`). Never in `AppConfig::profiles`: a
    /// Layer+ job starts the server with it and the next job goes back to the user's model.
    pub fn ming_layer(sdcpp_dir: &Path) -> Self {
        Self {
            id: MING_LAYER_PROFILE_ID.into(),
            display_name: "Layer+ (Ming-Image-0.2-Design-Layer)".into(),
            model: MING_LAYER.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: crate::catalog::MING_LAYER_DIT.path(sdcpp_dir),
            vae: crate::catalog::MING_LAYER_VAE.path(sdcpp_dir),
            text_encoder: crate::catalog::MING_LAYER_TEXT_ENCODER.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: Some(crate::catalog::MING_LAYER_TOKENIZER.path(sdcpp_dir)),
            backend_args: vec![],
            recommended_settings: RecommendedSettings::moss_image(),
            capabilities: ProfileCapabilities::moss_image(),
        }
    }

    /// Fork: SenseNova U1.6 for a hardware preset (`catalog::sensenova_files`): SenseNova's own GGUF,
    /// which holds the whole model (no text encoder, VAE or vision projector of its own).
    pub fn sensenova_u16(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        let diffusion = crate::catalog::sensenova_files(preset);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: SENSENOVA_PROFILE_ID.into(),
            display_name: format!("SenseNova U1.6 {quant} (text to image)"),
            model: SENSENOVA_U16.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: PathBuf::new(),
            text_encoder: PathBuf::new(),
            vision_projector: None,
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::sensenova_u16(),
            capabilities: ProfileCapabilities::text_to_image_only(),
        }
    }

    /// Fork: MiniMax H3 Image for a hardware preset (`catalog::minimax_h3_files`): Unsloth's GGUF, the
    /// MiniMax-H3 32B text encoder (18.2 GB, in RAM by default) and the image VAE (1.2 GB).
    pub fn minimax_h3(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        use crate::catalog::{MINIMAX_H3_TEXT_ENCODER, MINIMAX_H3_VAE};
        let diffusion = crate::catalog::minimax_h3_files(preset);
        let quant = diffusion.dest.rsplit("pruned-").next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: MINIMAX_H3_PROFILE_ID.into(),
            display_name: format!("MiniMax H3 Image {quant} (text to image, experimental)"),
            model: MINIMAX_H3.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: MINIMAX_H3_VAE.path(sdcpp_dir),
            text_encoder: MINIMAX_H3_TEXT_ENCODER.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::minimax_h3(),
            capabilities: ProfileCapabilities::text_to_image_only(),
        }
    }

    /// Fork: one file holds the whole model (SenseNova U1.6): no separate VAE or text encoder, so
    /// none is passed to the engine (empty paths).
    pub fn all_in_one(&self) -> bool {
        self.vae.as_os_str().is_empty() && self.text_encoder.as_os_str().is_empty()
    }

    /// Fork: Qwen-Image 2.1 Turbo in full 16-bit precision, whatever the card: the F16 image model
    /// (14.2 GB) and the 8-bit text encoder, with the official VAE and vision projector (shared with
    /// the 4-bit files, so only the image model and the text encoder are downloaded again).
    pub fn qwen21_f16(sdcpp_dir: &Path) -> Self {
        use crate::catalog::{official_vae, TEXT_ENCODER_Q8_0, TURBO_F16, VISION_PROJECTOR};
        Self {
            id: QWEN_F16_PROFILE_ID.into(),
            display_name: "Qwen-Image 2.1 Turbo F16 (full precision)".into(),
            model: QWEN_IMAGE_21.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: TURBO_F16.path(sdcpp_dir),
            vae: official_vae(sdcpp_dir).path(sdcpp_dir),
            text_encoder: TEXT_ENCODER_Q8_0.path(sdcpp_dir),
            vision_projector: Some(VISION_PROJECTOR.path(sdcpp_dir)),
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::default(),
            capabilities: ProfileCapabilities::default(),
        }
    }

    /// Fork: Qwen-Image 2.1 Uncensored Omni for a hardware preset (`catalog::omni_files`): chatrlabs'
    /// GGUF with the preset's Qwen-Image 2.1 text encoder, the official VAE and vision projector
    /// (shared with the Turbo files, so only the image model is new). Its Turbo LoRA comes with it.
    pub fn qwen21_omni(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        use crate::catalog::{official_vae, VISION_PROJECTOR};
        let diffusion = crate::catalog::omni_files(preset);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: OMNI_PROFILE_ID.into(),
            display_name: format!("Qwen-Image 2.1 Uncensored Omni {quant}"),
            model: QWEN_OMNI.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: official_vae(sdcpp_dir).path(sdcpp_dir),
            text_encoder: preset.text_encoder.path(sdcpp_dir),
            vision_projector: Some(VISION_PROJECTOR.path(sdcpp_dir)),
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::qwen21_omni(),
            capabilities: ProfileCapabilities::default(),
        }
    }

    /// The FLUX.3 Image Klein files for a hardware preset (`catalog::flux3_files`): leejet's GGUF,
    /// the Qwen3-VL 4B text encoder shared with Krea 2 (with its vision projector, so Prompt+ can
    /// look at the references) and the FLUX.2 VAE shared with MOSS-Image.
    pub fn flux3(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        let (diffusion, text_encoder) = crate::catalog::flux3_files(preset);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        Self {
            id: FLUX3_PROFILE_ID.into(),
            display_name: format!("FLUX.3 Image Klein {quant}"),
            model: FLUX3_KLEIN.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: crate::catalog::MOSS_VAE.path(sdcpp_dir),
            text_encoder: text_encoder.path(sdcpp_dir),
            vision_projector: Some(crate::catalog::QWEN3VL_4B_VISION.path(sdcpp_dir)),
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::flux3_klein(),
            capabilities: ProfileCapabilities::flux3_klein(),
        }
    }

    /// Fork: Ideogram 4.6 dev: leejet's Q4_K_M GGUF (5.8 GB), with the hardware preset's Qwen3-VL 8B text
    /// encoder and the FLUX.2 VAE (the files Qwen-Image 2.1 and FLUX.3 use, downloaded once).
    pub fn ideogram46(sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Self {
        Self {
            id: IDEOGRAM46_PROFILE_ID.into(),
            display_name: "Ideogram 4.6 dev Q4_K_M".into(),
            model: IDEOGRAM46.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: crate::catalog::IDEOGRAM46_Q4_K_M.path(sdcpp_dir),
            vae: crate::catalog::MOSS_VAE.path(sdcpp_dir),
            text_encoder: preset.text_encoder.path(sdcpp_dir),
            vision_projector: None,
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: RecommendedSettings::ideogram46(),
            capabilities: ProfileCapabilities::flux3_klein(),
        }
    }

    /// The Fibo 2.0 files for a hardware preset (`catalog::fibo2_files`): realrebelai's GGUF of Dev or
    /// Edit Turbo, with the Qwen3-VL 4B text encoder, its vision projector and the FLUX.2 VAE that
    /// FLUX.3 Image Klein uses (the same files).
    pub fn fibo2(sdcpp_dir: &Path, preset: &crate::catalog::Preset, edit: bool) -> Self {
        let (diffusion, text_encoder) = crate::catalog::fibo2_files(preset, edit);
        let quant = diffusion.dest.rsplit('-').next().unwrap_or("").trim_end_matches(".gguf");
        let (id, model, name, rec, caps) = if edit {
            (FIBO2_EDIT_PROFILE_ID, FIBO2_EDIT, "Fibo 2.0 Edit Turbo", RecommendedSettings::fibo2_edit_turbo(), ProfileCapabilities::fibo2_edit_turbo())
        } else {
            (FIBO2_DEV_PROFILE_ID, FIBO2_DEV, "Fibo 2.0 Dev", RecommendedSettings::fibo2_dev(), ProfileCapabilities::flux3_klein())
        };
        Self {
            id: id.into(),
            display_name: format!("{name} {quant}"),
            model: model.into(),
            source: ProfileSource::Official,
            scan_dir: None,
            diffusion_model: diffusion.path(sdcpp_dir),
            vae: crate::catalog::MOSS_VAE.path(sdcpp_dir),
            text_encoder: text_encoder.path(sdcpp_dir),
            vision_projector: Some(crate::catalog::QWEN3VL_4B_VISION.path(sdcpp_dir)),
            tokenizer: None,
            backend_args: vec![],
            recommended_settings: rec,
            capabilities: caps,
        }
    }

    /// The catalog profile `id` other than the official Qwen files ([`EXTRA_CATALOG_PROFILES`]).
    pub fn extra_catalog(id: &str, sdcpp_dir: &Path, preset: &crate::catalog::Preset) -> Option<Self> {
        match id {
            FIBO2_DEV_PROFILE_ID => Some(Self::fibo2(sdcpp_dir, preset, false)),
            FIBO2_EDIT_PROFILE_ID => Some(Self::fibo2(sdcpp_dir, preset, true)),
            QWEN_F16_PROFILE_ID => Some(Self::qwen21_f16(sdcpp_dir)),
            OMNI_PROFILE_ID => Some(Self::qwen21_omni(sdcpp_dir, preset)),
            FLUX3_PROFILE_ID => Some(Self::flux3(sdcpp_dir, preset)),
            IDEOGRAM46_PROFILE_ID => Some(Self::ideogram46(sdcpp_dir, preset)),
            KREA2_PROFILE_ID => Some(Self::krea2(sdcpp_dir, preset)),
            MOSS_PROFILE_ID => Some(Self::moss(sdcpp_dir, preset)),
            JUGGERNAUT_PROFILE_ID => Some(Self::juggernaut_moss_turbo(sdcpp_dir, preset)),
            MOSS_FRAME_PROFILE_ID => Some(Self::moss_frame(sdcpp_dir, preset)),
            SENSENOVA_PROFILE_ID => Some(Self::sensenova_u16(sdcpp_dir, preset)),
            MINIMAX_H3_PROFILE_ID => Some(Self::minimax_h3(sdcpp_dir, preset)),
            _ => None,
        }
    }

    /// Fork: the engine can write Prompt+ prompts with this model's text encoder (Qwen3-VL: every model
    /// but MOSS-Image, Juggernaut Moss and Moss-Frame, whose Qwen3.5 it cannot run as a writer, SenseNova, whose
    /// text side the engine does not run, and MiniMax H3, whose 32B encoder is MiniMax's own variant).
    /// Prompt+ for the others borrows another installed model's ([`AppConfig::prompt_writer`]).
    pub fn writes_prompts(&self) -> bool {
        !matches!(self.model.as_str(), MOSS_IMAGE_SFT | JUGGERNAUT_MOSS_TURBO | MOSS_FRAME | SENSENOVA_U16 | MINIMAX_H3)
    }

    /// Fork: every file this profile needs is there.
    pub fn installed(&self) -> bool {
        self.files().iter().all(|(_, f, required)| !*required || f.is_file())
    }

    /// The files are Qwen-Image 2.1's (the official ones or the user's own): the model Kokon's
    /// edits, prompt cache, Mac engine and LoRA library are built for.
    pub fn is_qwen(&self) -> bool {
        is_qwen_model(&self.model)
    }

    /// The files are Krea 2's.
    pub fn is_krea2(&self) -> bool {
        self.model == KREA2_TURBO
    }

    /// (label, path, required) for every model file.
    pub fn files(&self) -> Vec<(&'static str, &Path, bool)> {
        let mut v = vec![("Diffusion model", self.diffusion_model.as_path(), true)];
        // Fork: an all-in-one model (SenseNova) has neither.
        if !self.vae.as_os_str().is_empty() {
            v.push(("VAE", self.vae.as_path(), true));
        }
        if !self.text_encoder.as_os_str().is_empty() {
            v.push(("Text encoder (Qwen3-VL)", self.text_encoder.as_path(), true));
        }
        if let Some(p) = &self.vision_projector {
            v.push(("Vision projector (mmproj)", p.as_path(), true));
        }
        if let Some(p) = &self.tokenizer {
            v.push(("Tokenizer (tokenizer.json)", p.as_path(), true));
        }
        v
    }

    /// Files the user already had.
    pub fn user(diffusion_model: PathBuf, vae: PathBuf, text_encoder: PathBuf, vision_projector: Option<PathBuf>) -> Self {
        Self {
            id: USER_PROFILE_ID.into(),
            display_name: "Qwen-Image 2.1 (your files)".into(),
            source: ProfileSource::User,
            scan_dir: None,
            diffusion_model,
            vae,
            text_encoder,
            vision_projector,
            ..Self::default()
        }
    }

    /// The official Qwen-Image 2.1 files (the catalog's Krea 2 files are not: the Qwen update
    /// offers and budgets don't apply to them).
    pub fn is_official(&self) -> bool {
        self.source == ProfileSource::Official && self.id == OFFICIAL_PROFILE_ID
    }

    /// Files from Kokon's catalog (Qwen or Krea 2), not the user's own.
    pub fn from_catalog(&self) -> bool {
        self.source == ProfileSource::Official
    }

    fn same_files(&self, o: &ModelProfile) -> bool {
        (&self.diffusion_model, &self.vae, &self.text_encoder, &self.vision_projector, &self.tokenizer) == (&o.diffusion_model, &o.vae, &o.text_encoder, &o.vision_projector, &o.tokenizer)
    }

    pub fn model_name(&self) -> String {
        self.diffusion_model.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| self.display_name.clone())
    }
}

/// Fork: the language model that writes Prompt+ texts. The built-in one is each model's own text encoder
/// in Kokon's engine; Gemma 4 12B is an opt-in download that runs in llama.cpp (`writer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PromptPlusWriter {
    #[default]
    Builtin,
    Gemma4,
}

/// Fork: a model's sampling as the user set it in Settings → Models; None = the model's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelSampling {
    pub steps: Option<u32>,
    pub cfg_scale: Option<f32>,
    pub sampler: Option<String>,
}

impl ModelSampling {
    pub const MAX_STEPS: u32 = 150;
    pub const MAX_CFG: f32 = 30.0;

    pub fn is_empty(&self) -> bool {
        self.steps.is_none() && self.cfg_scale.is_none() && self.sampler.is_none()
    }

    /// Steps 1..=150, CFG 1..=30 (1 = off) at one decimal, a sampler without spaces; others unset.
    pub fn normalize(&mut self) {
        self.steps = self.steps.filter(|s| *s > 0).map(|s| s.min(Self::MAX_STEPS));
        self.cfg_scale = self.cfg_scale.filter(|c| c.is_finite() && *c > 0.0).map(|c| (c.clamp(1.0, Self::MAX_CFG) * 10.0).round() / 10.0);
        self.sampler = self.sampler.take().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.contains(char::is_whitespace));
    }

    /// The model's settings with these applied, and a note naming what changed ("" when nothing did).
    /// Steps other than the model's own leave its fixed schedules (Turbo sigmas) to the engine.
    pub fn apply(&self, rec: &RecommendedSettings) -> (RecommendedSettings, String) {
        let mut out = rec.clone();
        let mut parts = Vec::new();
        if let Some(s) = self.steps.filter(|s| *s != rec.steps) {
            out.steps = s;
            out.turbo_sigmas = false;
            parts.push(format!("{s} steps"));
        }
        if let Some(c) = self.cfg_scale.filter(|c| (*c - rec.cfg_scale.max(1.0)).abs() > 0.01) {
            out.cfg_scale = c;
            parts.push(if c <= 1.0 { "CFG off".into() } else { format!("CFG {c}") });
        }
        if let Some(s) = self.sampler.as_ref().filter(|s| **s != rec.sampler) {
            out.sampler = s.clone();
            parts.push(format!("sampler {s}"));
        }
        let note = if parts.is_empty() { String::new() } else { format!("Your model settings: {}.", parts.join(", ")) };
        (out, note)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppConfig {
    pub schema_version: u32,
    pub sdcpp_dir: PathBuf,
    /// stable-diffusion.cpp build that runs the model.
    pub gpu_backend: GpuBackend,
    pub server_port: u16,
    pub service_port: u16,
    /// Open the browser UI to other devices on the network (`remote_port`, all interfaces).
    /// Needs a password first (`remote::PasswordFile`). Changed only through `/remote`: a
    /// whole-config save keeps the current values (`Engine::set_config`).
    pub remote_access: bool,
    pub remote_port: u16,
    pub active_profile: String,
    pub profiles: Vec<ModelProfile>,
    /// ggml device name for diffusion + VAE, e.g. "cuda0" (see `sd-server --list-devices`).
    /// A name of another engine (e.g. "cuda0" with Vulkan) means device 0 of the active one.
    pub device: String,
    /// Fork: a second GPU (ggml device name, e.g. "cuda1") for the text encoder and the image
    /// decoder (VAE), so the image model has the first card to itself and the text encoder is not
    /// streamed from RAM (faster prompts and Prompt+). "" = off. See [`AppConfig::helper_device`].
    pub second_gpu: String,
    pub text_encoder_placement: TextEncoderPlacement,
    /// VRAM kept free, in GiB (passed as a negative `--max-vram`).
    pub vram_reserve_gib: f32,
    pub flash_attention: bool,
    /// Native CUDA SageAttention in the diffusion model (`--sage-attn`); ~1.5x faster
    /// steps at 2K on an RTX 5070 Ti with near-identical output. CUDA only (SM80+);
    /// ignored by other engines.
    pub sage_attention: bool,
    /// The card the engine runs on is too old for SageAttention (`GpuInfo::lacks_sage_attention`).
    /// Set by `Engine::config` from the detected GPU and shown in Settings; never read from
    /// the settings file.
    #[serde(skip_deserializing)]
    pub sage_unsupported: bool,
    /// Fork: the engine lists no card named `second_gpu` (a setting from a computer with more
    /// cards, or a card since removed): the engine starts without it. Set by `Engine::config`
    /// from `--list-devices`; never read from the settings file.
    #[serde(skip_deserializing)]
    pub second_gpu_missing: bool,
    /// VAE tile size in pixels (`--vae-tiling --vae-tile-size N`); 0 disables tiling.
    /// Untiled 2K decodes need ~18 GB, OOM and retry with 256px tiles (~22 s); 768px
    /// tiles decode 2K in ~4 s on a 16 GB card.
    pub vae_tile_size: u32,
    /// Storage type of the Qwen 2.1 prefix cache (text + reference K/V reused across steps,
    /// `--model-args qwen_image_2_1_prefix_cache_type=...`). "auto" picks FP32 whenever
    /// SageAttention is on: ~8 GiB for a 2 MP reference, which never fits on 16 GB, so every
    /// edit fell back to the full sequence. "q8_0" (~2.2 GiB at 2 MP) fits; "f16" halves FP32;
    /// "off" disables the cache.
    pub prefix_cache_type: String,
    /// Load all weights when the server starts (`--eager-load`) instead of on the first
    /// step of the first job (~7 s of per-segment loading).
    pub eager_load: bool,
    /// Upscaler model (file stem in the upscalers folder); the bundled MoSR runs when its file
    /// is missing.
    pub upscaler_model: String,
    /// Fork: who writes Prompt+ texts. Gemma 4 runs only once its files are installed
    /// ([`Self::gemma_writer_ready`]); until then the built-in writer does.
    pub prompt_plus_writer: PromptPlusWriter,
    /// Fork: the invisible AI watermark (TrustMark, watermark.rs) in every AI-made result, on by default
    /// (Settings → General). It is part of the machine-readable marking the EU AI Act asks for (Art.
    /// 50(2)); a tester outside the EU asked to turn it off. Off, results keep their XMP marking.
    pub ai_watermark: bool,
    /// Fork: an edit of a whole photo puts the original back wherever the result did not change
    /// (imaging::keep_unchanged), so faces and detail the edit was not about stay as sharp as in the
    /// photo instead of being redrawn at the model's size. On by default (Settings → General).
    pub keep_unchanged: bool,
    /// Fork: Fix faces (like ADetailer): after an image is made, faces the model drew small get a pass
    /// of their own at the model's size (face.rs, engine.rs). On by default (Settings → General).
    pub fix_faces: bool,
    /// Upscaler tile size in pixels; 0 = automatic (`planner::upscale_tile`).
    pub upscale_tile_size: u32,
    /// Share of the upscaler's result kept over a plain Lanczos enlargement (0..1; 1 = only
    /// the upscaler). Lower values tone down texture the model invents.
    pub upscale_blend: f32,
    /// Shrink the input before the upscaler so its x4 output is ~1.41x the target
    /// (`pipeline::prescale_size`): the model then sees the kind of image it was trained on,
    /// which avoided grid patterns on clean renders in an A/B on 8 images (2026-10-12).
    pub upscale_prescale: bool,
    pub extra_server_args: Vec<String>,
    /// Kokon's own engine for Apple Silicon (`engine-mac/`, `kokon-engine-mac serve`) instead of sd.cpp's Metal build:
    /// the GPU, the CPU's matrix unit and the Neural Engine together, ~4x faster text to image on an M2 Pro. Experimental;
    /// false in a new config, but the default on Macs with 16 GB+ since 0.12: the desktop app switches it on once at
    /// start (`macEngineDefaultDue` in src/lib/logic.ts) unless the user already chose (Settings → Performance). Text to image, edits with references, brushed edits, extending an
    /// image and Prompt+; no LoRAs or second passes yet (`Capabilities::mac_engine_unsupported`). sd.cpp stays the fallback,
    /// the engine on Windows and Linux and on smaller Macs.
    pub mac_engine: bool,
    pub output_dir: PathBuf,
    /// Results of a project the app sends go to `<output_dir>/<project title>/`, named with the
    /// date and time, instead of one folder per day. Off by default (Settings → General).
    pub project_folders: bool,
    pub keep_server_running: bool,
    /// Unload the model after this many minutes without work, also while a window or browser tab is
    /// open, so the GPU is free for other programs; the next job loads it again. 0 disables.
    pub idle_unload_minutes: u32,
    pub setup_complete: bool,
    /// Hardware preset chosen in the setup wizard (`catalog::PRESETS`).
    pub hardware_preset: String,
    /// Plan as if the GPU had this much VRAM (MiB); 0 = use the detected size. For testing
    /// smaller cards on a larger one, together with a VRAM ballast (scripts/dev).
    pub vram_override_mib: u64,
    /// System prompts of the prompt enhancer for text-to-image, edits and new images from
    /// references; "" = the built-in ones (`enhancer::T2I_SYSTEM_PROMPT`, `EDIT_SYSTEM_PROMPT`,
    /// `COMPOSE_SYSTEM_PROMPT`).
    pub enhancer_t2i_prompt: String,
    pub enhancer_edit_prompt: String,
    pub enhancer_compose_prompt: String,
    /// Fork: Prompt+ instructions per model id (`ModelProfile::model`), one for each kind of text
    /// (`enhancer::PromptKind`), used instead of the ones above for that model. "": the model's built-in
    /// ones (`enhancer::model_prompt`, Juggernaut Moss Turbo), else the general ones.
    pub enhancer_model_prompts: std::collections::BTreeMap<String, ModelPrompts>,
    /// Fork: the user's steps, CFG and sampler per model (profile id), Settings → Models. Unset fields
    /// keep the model's own (`RecommendedSettings`); a LoRA's own steps and CFG still win over them.
    pub model_sampling: std::collections::BTreeMap<String, ModelSampling>,
    /// The user's LoRAs (Settings → LoRA), each a copy in `lora_dir`. Changed only through the
    /// LoRA endpoints: a whole-config save keeps the current list (`Engine::set_config`).
    pub loras: Vec<LoraEntry>,
    /// Opaque UI preferences (last quality, resolution mode, aspect...).
    pub ui: serde_json::Value,
}

impl Default for AppConfig {
    fn default() -> Self {
        let sdcpp = default_sdcpp_dir();
        Self {
            schema_version: SCHEMA_VERSION,
            profiles: {
                let preset = crate::catalog::preset(crate::catalog::DEFAULT_PRESET).unwrap();
                std::iter::once(ModelProfile::official(&sdcpp, preset))
                    .chain(EXTRA_CATALOG_PROFILES.iter().filter_map(|id| ModelProfile::extra_catalog(id, &sdcpp, preset)))
                    .collect()
            },
            active_profile: OFFICIAL_PROFILE_ID.into(),
            sdcpp_dir: sdcpp,
            gpu_backend: GpuBackend::default(),
            server_port: DEFAULT_SERVER_PORT,
            service_port: DEFAULT_SERVICE_PORT,
            remote_access: false,
            remote_port: DEFAULT_REMOTE_PORT,
            device: "cuda0".into(),
            second_gpu: String::new(),
            text_encoder_placement: TextEncoderPlacement::Ram,
            vram_reserve_gib: 1.0,
            flash_attention: true,
            sage_attention: true,
            sage_unsupported: false,
            second_gpu_missing: false,
            vae_tile_size: 768,
            prefix_cache_type: "q8_0".into(),
            eager_load: true,
            upscaler_model: DEFAULT_UPSCALER.into(),
            prompt_plus_writer: PromptPlusWriter::Builtin,
            ai_watermark: true,
            keep_unchanged: true,
            fix_faces: true,
            upscale_tile_size: 0,
            upscale_blend: 1.0,
            upscale_prescale: false,
            extra_server_args: vec![],
            mac_engine: false,
            output_dir: default_output_dir(),
            project_folders: false,
            keep_server_running: false,
            idle_unload_minutes: 10,
            setup_complete: false,
            hardware_preset: crate::catalog::DEFAULT_PRESET.into(),
            vram_override_mib: 0,
            enhancer_t2i_prompt: String::new(),
            enhancer_edit_prompt: String::new(),
            enhancer_compose_prompt: String::new(),
            enhancer_model_prompts: Default::default(),
            model_sampling: Default::default(),
            loras: vec![],
            ui: serde_json::json!({}),
        }
    }
}

/// A LoRA the user loaded. Kokon's copy is `<lora_dir>/<id>.safetensors` (see `lora.rs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LoraEntry {
    /// File stem of the copy; also how requests name it.
    pub id: String,
    /// Shown in the app (the original file's name until the user renames it).
    pub name: String,
    /// The file the user picked (never changed by Kokon).
    pub source: PathBuf,
    /// Fork: the model it was checked against and is used with (`ModelProfile::model`); empty in
    /// LoRAs loaded before models had their own, which were all Qwen-Image 2.1's.
    pub model: String,
    pub weight: f32,
    /// Added in front of the prompt when the LoRA is used.
    pub trigger_words: String,
    /// On in every new project of the app (MCP never uses LoRAs).
    pub on_by_default: bool,
    /// Fork: steps and CFG while this LoRA is on (speed LoRAs: e.g. 4 steps at CFG 1); None =
    /// the model's own (`RecommendedSettings`).
    pub steps: Option<u32>,
    pub cfg_scale: Option<f32>,
    /// Fork: the LoRA's page (Hugging Face or Civitai) for "Suggest settings"; "" = none.
    pub link: String,
    /// Size of the copy in bytes.
    pub size: u64,
    /// From the check: the LoRA works only in part.
    pub warning: Option<String>,
    /// What the copy changed (split layers, alpha).
    pub notes: Vec<String>,
    pub added_at: String,
}

impl Default for LoraEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            source: PathBuf::new(),
            model: String::new(),
            weight: 1.0,
            trigger_words: String::new(),
            on_by_default: false,
            steps: None,
            cfg_scale: None,
            link: String::new(),
            size: 0,
            warning: None,
            notes: vec![],
            added_at: String::new(),
        }
    }
}

impl LoraEntry {
    /// The model it is for ([`LoraEntry::model`]; Qwen-Image 2.1 when not recorded).
    pub fn model_or_qwen(&self) -> &str {
        if self.model.trim().is_empty() { QWEN_IMAGE_21 } else { &self.model }
    }
}

/// The name of a model id (`ModelProfile::model`) in messages.
/// Fork: Qwen-Image 2.1's architecture (the Turbo files, the user's own, Uncensored Omni).
pub fn is_qwen_model(model: &str) -> bool {
    model == QWEN_IMAGE_21 || model == QWEN_OMNI
}

pub fn model_name(model: &str) -> String {
    match model {
        FLUX3_KLEIN => "FLUX.3 Image Klein".into(),
        FIBO2_DEV => "Fibo 2.0 Dev".into(),
        FIBO2_EDIT => "Fibo 2.0 Edit Turbo".into(),
        KREA2_TURBO => "Krea 2 Turbo".into(),
        MOSS_IMAGE_SFT => "MOSS-Image".into(),
        JUGGERNAUT_MOSS_TURBO => "Juggernaut Moss Turbo".into(),
        MOSS_FRAME => "Moss-Frame".into(),
        SENSENOVA_U16 => "SenseNova U1.6".into(),
        MINIMAX_H3 => "MiniMax H3 Image".into(),
        IDEOGRAM46 => "Ideogram 4.6 dev".into(),
        QWEN_IMAGE_21 | "" => "Qwen-Image 2.1".into(),
        QWEN_OMNI => "Qwen-Image 2.1 Uncensored Omni".into(),
        other => other.into(),
    }
}

impl LoraEntry {
    pub fn file_name(&self) -> String {
        format!("{}.safetensors", self.id)
    }
}

/// `QLS_OUTPUT_DIR` sets it for a new install (the Docker image's `/gallery` volume).
pub fn default_output_dir() -> PathBuf {
    if let Ok(p) = std::env::var("QLS_OUTPUT_DIR") {
        return PathBuf::from(p);
    }
    dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Pictures")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_NAME)
}

/// Where the setup wizard installs stable-diffusion.cpp and the models on a new install:
/// `%LOCALAPPDATA%\KokonData\sdcpp`.
pub fn default_sdcpp_dir() -> PathBuf {
    data_dir().join("sdcpp")
}

/// `%APPDATA%\Kokon` (roaming) — configuration.
pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("QLS_CONFIG_DIR") {
        return PathBuf::from(p);
    }
    migrate_dir(&dirs::config_dir().unwrap_or_else(std::env::temp_dir), LEGACY_CONFIG_DIR, APP_NAME)
}

/// `%LOCALAPPDATA%\KokonData` — gallery database, inputs, thumbnails, logs, models
/// installed by the setup screen.
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("QLS_DATA_DIR") {
        return PathBuf::from(p);
    }
    migrate_dir(&dirs::data_local_dir().unwrap_or_else(std::env::temp_dir), LEGACY_DATA_DIR, DATA_DIR_NAME)
}

/// The data folder of the app's previous name (for relocating stored paths).
fn legacy_data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join(LEGACY_DATA_DIR)
}

/// `base\new`, moving `base\old` there first if only the old folder exists (a rename on the
/// same drive). If the move fails, e.g. while a service of the old version still holds its
/// files, the old folder stays in use and the move is retried on the next start.
pub fn migrate_dir(base: &Path, old: &str, new: &str) -> PathBuf {
    let new_path = base.join(new);
    let old_path = base.join(old);
    // Unit tests must never move the real folders of this PC (tests call it with temp dirs).
    if cfg!(test) && !base.starts_with(std::env::temp_dir()) {
        return new_path;
    }
    if new_path.exists() || !old_path.is_dir() {
        return new_path;
    }
    match std::fs::rename(&old_path, &new_path) {
        Ok(()) => {
            tracing::info!("moved {} to {}", old_path.display(), new_path.display());
            new_path
        }
        Err(e) => {
            tracing::warn!("could not move {} to {} ({e}); using the old folder", old_path.display(), new_path.display());
            old_path
        }
    }
}

/// `p` inside the old data folder after that folder was moved: the same path in the new one.
fn relocate(p: &mut PathBuf, old: &Path, new: &Path) {
    if old.exists() || old == new {
        return;
    }
    if let Ok(rest) = p.strip_prefix(old) {
        *p = new.join(rest);
    }
}

impl AppConfig {
    pub fn path() -> PathBuf {
        config_dir().join("config.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            // Windows PowerShell 5.1 writes UTF-8 with a BOM; accept it.
            Ok(s) => match serde_json::from_str::<AppConfig>(s.trim_start_matches('\u{feff}')) {
                Ok(mut c) => {
                    if c.profiles.is_empty() {
                        c.profiles.push(ModelProfile::official(&c.sdcpp_dir, c.preset()));
                        c.active_profile = OFFICIAL_PROFILE_ID.into();
                    }
                    if c.schema_version < 8 {
                        // ESRGAN tile sizes don't carry over to MoSR, which picks its own by
                        // GPU memory. The custom upscalers folder key is ignored.
                        c.upscale_tile_size = 0;
                        // 0.9.0's default moves to the new one; a model picked by hand stays.
                        if c.upscaler_model.trim() == "4x-UltraSharp" {
                            c.upscaler_model = DEFAULT_UPSCALER.into();
                        }
                    }
                    if c.schema_version < 7 {
                        // Turbo only (2026-10-09): the official profile moves from the base
                        // Qwen-Image 2.1 weights to the preset's Turbo model, and every profile
                        // gets the new presets (the old step/CFG settings no longer exist).
                        let preset = c.preset();
                        for p in &mut c.profiles {
                            if p.id == OFFICIAL_PROFILE_ID {
                                let official = ModelProfile::official(&c.sdcpp_dir, preset);
                                p.display_name = official.display_name;
                                p.diffusion_model = official.diffusion_model;
                            }
                            p.recommended_settings = RecommendedSettings::default();
                        }
                    }
                    // Paths into the data folder of the app's old name (models installed by the
                    // setup screen) follow the folder to its new name.
                    if std::env::var("QLS_DATA_DIR").is_err() {
                        c.relocate_paths(&legacy_data_dir(), &data_dir());
                    }
                    if c.schema_version < 9 {
                        // Older files have no source: every profile but the official one is
                        // the user's.
                        for p in &mut c.profiles {
                            if p.id != OFFICIAL_PROFILE_ID {
                                p.source = ProfileSource::User;
                            }
                        }
                        c.keep_hand_edited_paths();
                    }
                    if c.schema_version < 10 && c.hardware_preset == "8gb" && c.vram_reserve_gib == 1.0 {
                        c.vram_reserve_gib = c.preset().vram_reserve_gib;
                    }
                    // Idle unload now also applies with a window open: the old default (15) moves
                    // to the new one; a value set by hand stays.
                    if c.schema_version < 11 && c.idle_unload_minutes == 15 {
                        c.idle_unload_minutes = 10;
                    }
                    // The official weights are always available as a profile, built for the
                    // configured folder and preset; the active one stays as it is.
                    c.normalize();
                    c.schema_version = c.schema_version.max(SCHEMA_VERSION);
                    c
                }
                Err(e) => {
                    tracing::warn!("config at {} is invalid ({e}); using defaults", path.display());
                    let _ = std::fs::copy(path, path.with_extension("json.invalid"));
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), AppError> {
        self.save_to(&Self::path())
    }

    /// Atomic write: temp file + rename.
    pub fn save_to(&self, path: &Path) -> Result<(), AppError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| AppError::io("create the settings folder", dir, e))?;
        }
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(AppError::internal)?;
        std::fs::write(&tmp, json).map_err(|e| AppError::io("write settings", &tmp, e))?;
        std::fs::rename(&tmp, path).map_err(|e| AppError::io("save settings", path, e))?;
        Ok(())
    }

    pub fn profile(&self) -> &ModelProfile {
        self.profiles.iter().find(|p| p.id == self.active_profile).unwrap_or(&self.profiles[0])
    }

    /// Fork: the installed model whose text encoder writes Prompt+ prompts for the active one when its
    /// own cannot ([`ModelProfile::writes_prompts`]): Qwen-Image 2.1's Qwen3-VL 8B first (the one
    /// Prompt+ was tuned with), then the models with the 4B. None when the active model writes its own.
    pub fn prompt_writer(&self) -> Option<&ModelProfile> {
        if self.profile().writes_prompts() {
            return None;
        }
        let order = [OFFICIAL_PROFILE_ID, USER_PROFILE_ID, OMNI_PROFILE_ID, QWEN_F16_PROFILE_ID, FLUX3_PROFILE_ID, KREA2_PROFILE_ID, FIBO2_DEV_PROFILE_ID, FIBO2_EDIT_PROFILE_ID];
        order.iter().filter_map(|id| self.profiles.iter().find(|p| p.id == *id)).find(|p| p.writes_prompts() && p.installed())
    }

    /// Fork: Gemma 4 writes Prompt+ texts: chosen in Settings and its engine and model installed.
    pub fn gemma_writer_ready(&self) -> bool {
        self.prompt_plus_writer == PromptPlusWriter::Gemma4 && crate::catalog::writer_downloads(self.gpu_backend).iter().all(|d| d.is_present(&self.sdcpp_dir))
    }

    pub fn user_profile(&self) -> Option<&ModelProfile> {
        self.profiles.iter().find(|p| p.id == USER_PROFILE_ID)
    }

    /// Keeps the invariants every saved config has: the official profile exists and points to
    /// the official files of the configured folder and preset (its tuning is kept), the Krea 2
    /// Turbo profile exists right after it (rebuilt from the catalog every time), every other
    /// profile is the user's, and the active profile exists.
    pub fn normalize(&mut self) {
        // A prompt equal to the built-in one is saved as "" so it follows future defaults.
        for (custom, default) in [
            (&mut self.enhancer_t2i_prompt, crate::enhancer::T2I_SYSTEM_PROMPT),
            (&mut self.enhancer_edit_prompt, crate::enhancer::EDIT_SYSTEM_PROMPT),
            (&mut self.enhancer_compose_prompt, crate::enhancer::COMPOSE_SYSTEM_PROMPT),
        ] {
            if custom.trim().is_empty() || custom.trim() == default {
                custom.clear();
            }
        }
        // Per model: only the user's own texts are kept (the built-in ones follow future defaults).
        let general = |kind| match kind {
            crate::enhancer::PromptKind::New => crate::enhancer::T2I_SYSTEM_PROMPT,
            crate::enhancer::PromptKind::Edit => crate::enhancer::EDIT_SYSTEM_PROMPT,
            crate::enhancer::PromptKind::Compose => crate::enhancer::COMPOSE_SYSTEM_PROMPT,
            crate::enhancer::PromptKind::Area => crate::enhancer::AREA_SYSTEM_PROMPT,
            crate::enhancer::PromptKind::Expand => crate::enhancer::EXPAND_SYSTEM_PROMPT,
        };
        for (model, prompts) in self.enhancer_model_prompts.iter_mut() {
            for kind in crate::enhancer::PromptKind::ALL {
                let builtin = crate::enhancer::model_prompt(model, kind).unwrap_or_else(|| general(kind));
                let text = prompts.get_mut(kind);
                if text.trim().is_empty() || text.trim() == builtin.trim() || text.trim() == crate::enhancer::PLAIN_AREA_SYSTEM_PROMPT {
                    text.clear();
                }
            }
        }
        self.enhancer_model_prompts.retain(|_, p| !p.is_empty());
        for m in self.model_sampling.values_mut() {
            m.normalize();
        }
        self.model_sampling.retain(|_, m| !m.is_empty());
        for p in &mut self.profiles {
            p.source = if p.id == OFFICIAL_PROFILE_ID || EXTRA_CATALOG_PROFILES.contains(&p.id.as_str()) { ProfileSource::Official } else { ProfileSource::User };
            if p.model.trim().is_empty() {
                p.model = QWEN_IMAGE_21.into();
            }
        }
        let mut official = ModelProfile::official(&self.sdcpp_dir, self.preset());
        match self.profiles.iter_mut().find(|p| p.id == OFFICIAL_PROFILE_ID) {
            Some(p) => {
                official.recommended_settings = p.recommended_settings.clone();
                official.backend_args = p.backend_args.clone();
                official.capabilities = p.capabilities.clone();
                *p = official;
            }
            None => self.profiles.insert(0, official),
        }
        // Krea 2 Turbo and MOSS-Image: always offered right after the official files; only their
        // extra server arguments are the user's.
        for (i, id) in EXTRA_CATALOG_PROFILES.iter().enumerate() {
            let mut extra = ModelProfile::extra_catalog(id, &self.sdcpp_dir, self.preset()).expect("a catalog profile");
            if let Some(at) = self.profiles.iter().position(|p| p.id == *id) {
                extra.backend_args = self.profiles.remove(at).backend_args;
            }
            self.profiles.insert(1 + i, extra);
        }
        if !self.profiles.iter().any(|p| p.id == self.active_profile) {
            self.active_profile = OFFICIAL_PROFILE_ID.into();
        }
    }

    /// Before schema 9, own files were set by editing the official profile's paths
    /// (Settings → Models, or config.json by hand). When those files are all there, they move
    /// to the user profile (active if the official one was), so presets can't overwrite them.
    fn keep_hand_edited_paths(&mut self) {
        let canonical = ModelProfile::official(&self.sdcpp_dir, self.preset());
        let Some(p) = self.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID) else { return };
        if p.same_files(&canonical) || !p.files().iter().all(|(_, f, _)| f.is_file()) || self.user_profile().is_some() {
            return;
        }
        let mut user = ModelProfile::user(p.diffusion_model.clone(), p.vae.clone(), p.text_encoder.clone(), p.vision_projector.clone());
        user.recommended_settings = p.recommended_settings.clone();
        user.backend_args = p.backend_args.clone();
        tracing::info!("model paths edited on the official profile moved to the profile of your own files");
        self.profiles.push(user);
        if self.active_profile == OFFICIAL_PROFILE_ID {
            self.active_profile = USER_PROFILE_ID.into();
        }
    }

    /// Saves the user's own files as the user profile and makes it active. Tuning of an
    /// earlier user profile is kept.
    pub fn set_user_files(&mut self, mut profile: ModelProfile) {
        profile.id = USER_PROFILE_ID.into();
        profile.source = ProfileSource::User;
        if let Some(old) = self.user_profile() {
            profile.recommended_settings = old.recommended_settings.clone();
            profile.backend_args = old.backend_args.clone();
        }
        self.profiles.retain(|p| p.id != USER_PROFILE_ID);
        self.profiles.push(profile);
        self.active_profile = USER_PROFILE_ID.into();
    }

    /// The active model uses the texture-fix VAE (#21).
    pub fn uses_improved_vae(&self) -> bool {
        self.profile().vae.file_name().is_some_and(|n| n.eq_ignore_ascii_case(crate::catalog::VAE.file_name()))
    }

    /// Makes the active model use the texture-fix VAE in the app's folder, once downloaded. The
    /// official files switch by themselves (`catalog::official_vae`); the user's own profile
    /// points to it instead of their VAE, which stays where it is.
    pub fn use_improved_vae(&mut self) {
        let vae = crate::catalog::VAE.path(&self.sdcpp_dir);
        let active = self.active_profile.clone();
        if let Some(p) = self.profiles.iter_mut().find(|p| p.id == active && p.source == ProfileSource::User) {
            p.vae = vae;
        }
        self.normalize();
    }

    /// Makes the active model use the Q4_K_M image model in the app's folder, once downloaded.
    /// The official files switch by themselves (`catalog::official_dit`); the user's own profile
    /// points to it instead of their file, which stays where it is.
    pub fn use_new_dit(&mut self) {
        let dit = crate::catalog::TURBO_Q4_K_M.path(&self.sdcpp_dir);
        let active = self.active_profile.clone();
        if let Some(p) = self.profiles.iter_mut().find(|p| p.id == active && p.source == ProfileSource::User) {
            p.diffusion_model = dit;
        }
        self.normalize();
    }

    /// Makes the official files the active model (they may still need downloading).
    pub fn use_official(&mut self) {
        self.normalize();
        self.active_profile = OFFICIAL_PROFILE_ID.into();
    }

    /// Makes the Krea 2 Turbo files the active model (they may still need downloading).
    pub fn use_krea2(&mut self) {
        self.use_extra_catalog(KREA2_PROFILE_ID);
    }

    /// Makes the catalog profile `id` ([`EXTRA_CATALOG_PROFILES`]) the active model (its files
    /// may still need downloading).
    pub fn use_extra_catalog(&mut self, id: &str) {
        self.normalize();
        if EXTRA_CATALOG_PROFILES.contains(&id) {
            self.active_profile = id.into();
        }
    }

    /// Model files of the active profile that are not there (label, path).
    pub fn missing_files(&self) -> Vec<(&'static str, PathBuf)> {
        self.profile().files().into_iter().filter(|(_, p, required)| *required && !p.is_file()).map(|(l, p, _)| (l, p.to_path_buf())).collect()
    }

    /// Why the inference server cannot start: the engine or a model file is missing.
    /// The active model cannot run on the chosen engine. MiniMax H3 Image on Vulkan: the driver reset
    /// the card ("device lost") at the first step (Kokon Modal 1.0, RTX 3090, Windows 11), as in
    /// upstream's open reports of H3 on Vulkan.
    pub fn engine_error(&self) -> Option<AppError> {
        (self.gpu_backend == GpuBackend::Vulkan && self.profile().id == MINIMAX_H3_PROFILE_ID).then(|| {
            AppError::invalid(
                "MiniMax H3 Image does not run on the Vulkan engine yet. Choose another model, or on an NVIDIA card \
                 switch to the CUDA engine (Settings → Models → Set up models…).",
            )
        })
    }

    pub fn missing_files_error(&self) -> Option<AppError> {
        let exe = self.server_exe();
        if !exe.is_file() && self.uses_mac_engine() {
            return Some(
                AppError::new(ErrorCode::MissingModel, format!("Kokon's Mac engine was not found in {}.", exe.parent().unwrap_or(&exe).display()))
                    .suggest("Turn off Kokon's Mac engine in Settings → Performance to use the standard engine."),
            );
        }
        if !exe.is_file() {
            return Some(
                AppError::new(ErrorCode::MissingModel, format!("sd-server was not found in {}.", self.engine_dir().display()))
                    .suggest("Install it from Settings → Models → Set up models…, or set the stable-diffusion.cpp folder in Settings."),
            );
        }
        let missing = self.missing_files();
        let (label, path) = missing.first()?;
        let more = match missing.len() {
            1 => String::new(),
            n => format!(" (and {} more)", n - 1),
        };
        // Fork: a catalog model chosen before it was downloaded (Settings → Models) just needs its download.
        let suggestion = if self.profile().from_catalog() && !self.profile().is_official() {
            "It is not downloaded yet: press Download next to the model menu at the top (or click here to open Setup)."
        } else {
            "If it is on a drive that is not connected, connect it and try again. Otherwise open Setup to find the file again, choose other files, or download the missing ones."
        };
        Some(AppError::new(ErrorCode::MissingModel, format!("{label} not found: {}{more}", path.display())).suggest(suggestion))
    }

    /// VRAM (MiB) the user's own files take beyond the official ones, which the planner's
    /// budgets were measured with: a larger diffusion model (and, with unified memory, a larger
    /// text encoder) leaves less room for the images. 0 for the official files.
    pub fn model_vram_extra_mib(&self, unified: bool) -> u64 {
        let p = self.profile();
        if p.is_official() {
            return 0;
        }
        let size = |f: &Path| std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        let te = size(&p.text_encoder) + p.vision_projector.as_deref().map(size).unwrap_or(0);
        extra_weights_mib(size(&p.diffusion_model), te, unified)
    }

    pub fn relocate_paths(&mut self, old: &Path, new: &Path) {
        relocate(&mut self.sdcpp_dir, old, new);
        for p in &mut self.profiles {
            for f in [&mut p.diffusion_model, &mut p.vae, &mut p.text_encoder].into_iter().filter(|f| !f.as_os_str().is_empty()) {
                relocate(f, old, new);
            }
            for v in [p.vision_projector.as_mut(), p.tokenizer.as_mut()].into_iter().flatten() {
                relocate(v, old, new);
            }
        }
    }

    pub fn preset(&self) -> &'static crate::catalog::Preset {
        crate::catalog::preset(&self.hardware_preset).unwrap_or_else(|| crate::catalog::preset(crate::catalog::DEFAULT_PRESET).unwrap())
    }

    /// Uses `preset`'s runtime settings, and its files for the official profile (tuning kept).
    /// The active profile stays: a preset never replaces the user's own files. Setup also calls
    /// [`Self::use_official`] when it installs the official files.
    pub fn apply_preset(&mut self, preset: &crate::catalog::Preset) {
        self.hardware_preset = preset.id.into();
        self.text_encoder_placement = preset.text_encoder_placement;
        self.vram_reserve_gib = preset.vram_reserve_gib;
        self.normalize();
    }

    /// VRAM the planner should assume: the override when set, otherwise the detected size.
    pub fn planning_vram_mib(&self, detected: Option<u64>) -> Option<u64> {
        if self.vram_override_mib > 0 { Some(self.vram_override_mib) } else { detected }
    }

    /// Folder of the active stable-diffusion.cpp build.
    pub fn engine_dir(&self) -> PathBuf {
        match self.gpu_backend.engine_subdir() {
            "" => self.sdcpp_dir.clone(),
            sub => self.sdcpp_dir.join(sub),
        }
    }

    pub fn server_exe(&self) -> PathBuf {
        if self.uses_mac_engine() {
            return self.mac_engine_exe();
        }
        self.engine_dir().join(if cfg!(windows) { "sd-server.exe" } else { "sd-server" })
    }

    /// Kokon's Mac engine, on or off: the copy inside the app (next to kokon-service; `tauri dev` puts one there too),
    /// else the one `engine-mac/tools/install-dev.sh` puts in the stable-diffusion.cpp folder.
    pub fn mac_engine_exe(&self) -> PathBuf {
        let here = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
        mac_engine_in(here.as_deref(), &self.sdcpp_dir)
    }

    /// Kokon's Mac engine runs instead of sd-server: chosen in Settings, on the Metal backend only.
    pub fn uses_mac_engine(&self) -> bool {
        // Kokon's Mac engine runs Qwen-Image 2.1 only; other models always run on sd-server.
        // Fork: nor the 16-bit Qwen files (the Mac engine is checked against the 4-bit file only).
        // Uncensored Omni runs on it with LoRAs (its Turbo LoRA); a job with CFG goes to sd-server
        // (`engine::job_config`).
        let other = self.profiles.iter().find(|p| p.id == self.active_profile).is_some_and(|p| !p.is_qwen() || p.id == QWEN_F16_PROFILE_ID);
        self.mac_engine && self.gpu_backend == GpuBackend::Metal && !other
    }

    /// The configured device when it belongs to the active engine, else its first GPU.
    pub fn effective_device(&self) -> String {
        let dev = self.device.trim().to_ascii_lowercase();
        let prefix = self.gpu_backend.device_prefix();
        match dev.strip_prefix(prefix) {
            Some(i) if !i.is_empty() && i.chars().all(|c| c.is_ascii_digit()) => dev,
            // Engines number their devices independently: fall back to the first one.
            _ => format!("{prefix}0"),
        }
    }

    /// Fork: the second GPU for the text encoder and the decoder, when one is set, belongs to the
    /// active engine (CUDA or Vulkan; not on a Mac) and is not the image model's card.
    pub fn helper_device(&self) -> Option<String> {
        if self.gpu_backend == GpuBackend::Metal || self.second_gpu_missing {
            return None;
        }
        let dev = self.second_gpu.trim().to_ascii_lowercase();
        let i = dev.strip_prefix(self.gpu_backend.device_prefix())?;
        (!i.is_empty() && i.chars().all(|c| c.is_ascii_digit()) && dev != self.effective_device()).then_some(dev)
    }

    /// `--vae-tile-size` the engine runs with: the setting, at most
    /// [`crate::planner::VULKAN_VAE_TILE`] on Vulkan; 0 = no server-side tiling.
    pub fn server_vae_tile_size(&self) -> u32 {
        match self.gpu_backend {
            GpuBackend::Vulkan => self.vae_tile_size.min(crate::planner::VULKAN_VAE_TILE),
            _ => self.vae_tile_size,
        }
    }

    /// SageAttention is requested and the engine and card support it.
    pub fn uses_sage_attention(&self) -> bool {
        self.sage_attention && !self.sage_unsupported && self.gpu_backend == GpuBackend::Cuda
    }

    /// Folder of the upscaler (`--hires-upscalers-dir`).
    /// Kokon's copies of the user's LoRAs (`--lora-model-dir`). Not `models/loras`, where users
    /// and tools keep their own files: the engine would list those too.
    pub fn lora_dir(&self) -> PathBuf {
        self.sdcpp_dir.join("models").join("kokon-loras")
    }

    pub fn upscalers_dir(&self) -> PathBuf {
        crate::catalog::join_rel(&self.sdcpp_dir, crate::catalog::UPSCALERS_SUBDIR)
    }

    /// The upscaler that runs (name, file): the chosen model when its file is in the upscalers
    /// folder (sd-server resolves `<dir>/<name>.<ext>` the same way), else the bundled MoSR.
    pub fn upscaler(&self) -> Option<(String, PathBuf)> {
        let name = self.upscaler_model.trim();
        if name == LANCZOS {
            return None;
        }
        let dir = self.upscalers_dir();
        if !name.is_empty() && name != crate::catalog::UPSCALER_NAME {
            if let Some(p) = UPSCALER_EXTENSIONS.iter().map(|e| dir.join(format!("{name}.{e}"))).find(|p| p.is_file()) {
                return Some((name.to_string(), p));
            }
        }
        let d = crate::catalog::UPSCALER;
        d.is_present(&self.sdcpp_dir).then(|| (crate::catalog::UPSCALER_NAME.to_string(), d.path(&self.sdcpp_dir)))
    }

    /// The file of [`Self::upscaler`].
    pub fn upscaler_file(&self) -> Option<PathBuf> {
        self.upscaler().map(|(_, p)| p)
    }

    /// A save from a browser (another device) changes the app's settings, not the computer's:
    /// folders, model files, ports, engine arguments and network access keep their values in
    /// `current`. Those take a path on the server or decide what runs there, and only the
    /// desktop app (or the config file) sets them.
    pub fn keep_computer_settings(&mut self, current: &AppConfig) {
        self.sdcpp_dir = current.sdcpp_dir.clone();
        self.output_dir = current.output_dir.clone();
        self.profiles = current.profiles.clone();
        self.active_profile = current.active_profile.clone();
        self.extra_server_args = current.extra_server_args.clone();
        self.server_port = current.server_port;
        self.service_port = current.service_port;
        self.remote_access = current.remote_access;
        self.remote_port = current.remote_port;
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if self.server_port == self.service_port {
            return Err(AppError::new(ErrorCode::InvalidConfig, "The inference server and the app service cannot use the same port."));
        }
        if self.remote_port == self.server_port || self.remote_port == self.service_port {
            return Err(AppError::new(ErrorCode::InvalidConfig, "The port for other devices must differ from the app's own ports."));
        }
        if self.server_port < 1024 || self.service_port < 1024 || self.remote_port < 1024 {
            return Err(AppError::new(ErrorCode::InvalidConfig, "Ports must be 1024 or higher."));
        }
        if !(0.0..=64.0).contains(&self.vram_reserve_gib) {
            return Err(AppError::new(ErrorCode::InvalidConfig, "VRAM reserve must be between 0 and 64 GiB."));
        }
        if self.device.trim().is_empty() || !self.device.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(AppError::new(ErrorCode::InvalidConfig, "Device must be a backend name such as cuda0."));
        }
        if self.prefix_cache_type.is_empty() || !self.prefix_cache_type.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(AppError::new(ErrorCode::InvalidConfig, "Prefix cache type must be auto, off, or a weight type such as q8_0 or f16."));
        }
        if self.profiles.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidConfig, "No model profile configured."));
        }
        if !(0.0..=1.0).contains(&self.upscale_blend) {
            return Err(AppError::new(ErrorCode::InvalidConfig, "Upscaler blend must be between 0 and 100 %."));
        }
        if self.vram_override_mib != 0 && !(4096..=196_608).contains(&self.vram_override_mib) {
            return Err(AppError::new(ErrorCode::InvalidConfig, "Simulated VRAM must be between 4096 and 196608 MiB (or 0 to detect it)."));
        }
        let max = crate::enhancer::MAX_SYSTEM_PROMPT_CHARS;
        if [&self.enhancer_t2i_prompt, &self.enhancer_edit_prompt, &self.enhancer_compose_prompt].into_iter().map(String::as_str).chain(self.enhancer_model_prompts.values().flat_map(|p| crate::enhancer::PromptKind::ALL.map(|k| p.get(k)))).any(|p| p.chars().count() > max) {
            return Err(AppError::new(ErrorCode::InvalidConfig, format!("Prompt enhancer instructions can be at most {max} characters.")));
        }
        Ok(())
    }
}

/// [`AppConfig::model_vram_extra_mib`] for files of these sizes (bytes; text encoder plus
/// vision projector together). Smaller files give nothing back: the budgets stay as measured
/// (with the Q4_K; the default Q4_K_M counts its extra ~140 MiB).
fn extra_weights_mib(diffusion: u64, text_encoder: u64, unified: bool) -> u64 {
    use crate::catalog::{TEXT_ENCODER_Q4_K_M, TURBO_Q4_K, VISION_PROJECTOR};
    let mut extra = diffusion.saturating_sub(TURBO_Q4_K.size);
    if unified {
        extra += text_encoder.saturating_sub(TEXT_ENCODER_Q4_K_M.size + VISION_PROJECTOR.size);
    }
    extra >> 20
}

/// See [`AppConfig::mac_engine_exe`]: `app_dir` is kokon-service's folder.
fn mac_engine_in(app_dir: Option<&Path>, sdcpp_dir: &Path) -> PathBuf {
    app_dir.map(|d| d.join(MAC_ENGINE_EXE)).filter(|p| p.is_file()).unwrap_or_else(|| sdcpp_dir.join(MAC_ENGINE_DIR).join(MAC_ENGINE_EXE))
}

/// Fork: one model's own Prompt+ instructions, one per kind of text (`enhancer::PromptKind`); "" uses the
/// model's built-in ones, else the general ones. A plain string (0.12.1036 kept only new images) is read
/// as the instructions for new images.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "ModelPromptsRepr")]
pub struct ModelPrompts {
    pub new: String,
    pub edit: String,
    pub compose: String,
    pub area: String,
    pub expand: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ModelPromptsRepr {
    New(String),
    All {
        #[serde(default)]
        new: String,
        #[serde(default)]
        edit: String,
        #[serde(default)]
        compose: String,
        #[serde(default)]
        area: String,
        #[serde(default)]
        expand: String,
    },
}

impl From<ModelPromptsRepr> for ModelPrompts {
    fn from(r: ModelPromptsRepr) -> Self {
        match r {
            ModelPromptsRepr::New(new) => Self { new, ..Default::default() },
            ModelPromptsRepr::All { new, edit, compose, area, expand } => Self { new, edit, compose, area, expand },
        }
    }
}

impl ModelPrompts {
    pub fn get(&self, kind: crate::enhancer::PromptKind) -> &str {
        use crate::enhancer::PromptKind::*;
        match kind {
            New => &self.new,
            Edit => &self.edit,
            Compose => &self.compose,
            Area => &self.area,
            Expand => &self.expand,
        }
    }

    pub fn get_mut(&mut self, kind: crate::enhancer::PromptKind) -> &mut String {
        use crate::enhancer::PromptKind::*;
        match kind {
            New => &mut self.new,
            Edit => &mut self.edit,
            Compose => &mut self.compose,
            Area => &mut self.area,
            Expand => &mut self.expand,
        }
    }

    pub fn is_empty(&self) -> bool {
        crate::enhancer::PromptKind::ALL.iter().all(|k| self.get(*k).trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_gpu_only_when_it_is_another_card_of_the_engine() {
        let mut c = AppConfig { gpu_backend: GpuBackend::Cuda, device: "cuda0".into(), ..Default::default() };
        assert_eq!(c.helper_device(), None, "off by default");
        c.second_gpu = "CUDA1".into();
        assert_eq!(c.helper_device().as_deref(), Some("cuda1"));
        c.second_gpu_missing = true;
        assert_eq!(c.helper_device(), None, "a card the engine does not list");
        c.second_gpu_missing = false;
        c.second_gpu = "cuda0".into();
        assert_eq!(c.helper_device(), None, "the image model's own card");
        c.second_gpu = "vulkan1".into();
        assert_eq!(c.helper_device(), None, "a device of the other engine");
        c.gpu_backend = GpuBackend::Vulkan;
        c.device = "vulkan0".into();
        assert_eq!(c.helper_device().as_deref(), Some("vulkan1"));
    }

    #[test]
    fn mac_engine_inside_the_app_first() {
        let app = tempfile::tempdir().unwrap();
        let sdcpp = tempfile::tempdir().unwrap();
        let dev = sdcpp.path().join(MAC_ENGINE_DIR).join(MAC_ENGINE_EXE);
        assert_eq!(mac_engine_in(Some(app.path()), sdcpp.path()), dev);
        assert_eq!(mac_engine_in(None, sdcpp.path()), dev);
        std::fs::write(app.path().join(MAC_ENGINE_EXE), b"").unwrap();
        assert_eq!(mac_engine_in(Some(app.path()), sdcpp.path()), app.path().join(MAC_ENGINE_EXE));
    }

    /// Empty files at every path of `p`.
    fn touch_files(p: &ModelProfile) {
        for (_, f, _) in p.files() {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b"").unwrap();
        }
    }

    fn own_files(dir: &Path) -> ModelProfile {
        let m = dir.join("ComfyUI").join("models");
        ModelProfile::user(m.join("diffusion_models").join("turbo_int8.safetensors"), m.join("vae").join("vae.safetensors"), m.join("text_encoders").join("qwen3vl_fused.safetensors"), None)
    }

    #[test]
    fn enhancer_prompts_default_blank_and_are_capped() {
        let mut c = AppConfig::default();
        assert!(c.enhancer_t2i_prompt.is_empty() && c.enhancer_edit_prompt.is_empty(), "built-in by default");
        // Older settings files have no such keys.
        let old: AppConfig = serde_json::from_str(r#"{"schemaVersion":9}"#).unwrap();
        assert!(old.enhancer_edit_prompt.is_empty() && old.enhancer_compose_prompt.is_empty());
        // A restored default is saved blank, so it follows future defaults; a custom one stays.
        c.enhancer_t2i_prompt = format!("{}\n", crate::enhancer::T2I_SYSTEM_PROMPT);
        c.enhancer_edit_prompt = "Retouch jewelry only.".into();
        c.normalize();
        assert_eq!((c.enhancer_t2i_prompt.as_str(), c.enhancer_edit_prompt.as_str()), ("", "Retouch jewelry only."));
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["enhancerEditPrompt"], "Retouch jewelry only.");
        assert!(c.validate().is_ok());
        c.enhancer_compose_prompt = format!(" {} ", crate::enhancer::COMPOSE_SYSTEM_PROMPT);
        c.normalize();
        assert!(c.enhancer_compose_prompt.is_empty());
        c.enhancer_edit_prompt = "x".repeat(crate::enhancer::MAX_SYSTEM_PROMPT_CHARS + 1);
        assert!(c.validate().is_err());
        c.enhancer_edit_prompt.clear();
        c.enhancer_compose_prompt = "x".repeat(crate::enhancer::MAX_SYSTEM_PROMPT_CHARS + 1);
        assert!(c.validate().is_err());
    }

    #[test]
    fn hand_edited_official_paths_move_to_the_user_profile() {
        let dir = tempfile::tempdir().unwrap();
        let sd = dir.path().join("sd");
        let mine = own_files(dir.path());
        touch_files(&mine);
        // badraymen's config (#14): the official profile pointed at ComfyUI files by hand.
        let mut old = AppConfig { sdcpp_dir: sd.clone(), schema_version: 8, ..AppConfig::default() };
        old.normalize();
        let p = &mut old.profiles[0];
        (p.diffusion_model, p.vae, p.text_encoder, p.vision_projector) = (mine.diffusion_model.clone(), mine.vae.clone(), mine.text_encoder.clone(), None);
        p.backend_args = vec!["--x".into()];
        let path = dir.path().join("config.json");
        old.save_to(&path).unwrap();
        let c = AppConfig::load_from(&path);
        assert_eq!(c.active_profile, USER_PROFILE_ID, "the edited files stay in use");
        let user = c.profile();
        assert_eq!((user.source, user.diffusion_model.clone(), user.vision_projector.clone()), (ProfileSource::User, mine.diffusion_model.clone(), None));
        assert_eq!(user.backend_args, vec!["--x".to_string()]);
        assert_eq!(user.model, QWEN_IMAGE_21);
        let off = c.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID).unwrap();
        assert!(off.same_files(&ModelProfile::official(&sd, c.preset())) && off.is_official(), "the official profile is official again");
        c.save_to(&path).unwrap();
        assert_eq!(AppConfig::load_from(&path), c, "nothing changes on the next load");

        // Edited paths whose files are gone are not kept: back to the official files.
        std::fs::remove_file(&mine.vae).unwrap();
        old.save_to(&path).unwrap();
        let c = AppConfig::load_from(&path);
        assert_eq!((c.active_profile.as_str(), c.profiles.len()), (OFFICIAL_PROFILE_ID, 1 + EXTRA_CATALOG_PROFILES.len()), "the official and the extra catalog profiles");
        assert!(c.profile().same_files(&ModelProfile::official(&sd, c.preset())));
    }

    #[test]
    fn presets_never_replace_the_users_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = AppConfig { sdcpp_dir: dir.path().join("sd"), ..AppConfig::default() };
        c.normalize();
        let mut mine = own_files(dir.path());
        mine.scan_dir = Some(dir.path().join("ComfyUI"));
        c.set_user_files(mine.clone());
        c.profiles.iter_mut().find(|p| p.id == USER_PROFILE_ID).unwrap().recommended_settings.area_fast = 768 * 768;
        c.apply_preset(crate::catalog::preset("32gb").unwrap());
        assert_eq!(c.active_profile, USER_PROFILE_ID);
        assert_eq!((c.profile().text_encoder.clone(), c.hardware_preset.as_str()), (mine.text_encoder.clone(), "32gb"));
        let off = c.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID).unwrap();
        assert!(off.text_encoder.ends_with("Qwen3VL-8B-Instruct-Q8_0.gguf"), "the official profile follows the preset");
        // Choosing files again keeps the tuning; switching to the official files keeps them.
        c.set_user_files(own_files(dir.path()));
        assert_eq!(c.profile().recommended_settings.area_fast, 768 * 768);
        assert_eq!(c.profiles.len(), 2 + EXTRA_CATALOG_PROFILES.len());
        c.use_official();
        assert_eq!(c.active_profile, OFFICIAL_PROFILE_ID);
        assert!(c.user_profile().is_some(), "the user's profile is never deleted");
        // The official files follow the folder.
        c.sdcpp_dir = dir.path().join("elsewhere");
        c.normalize();
        assert!(c.profile().diffusion_model.starts_with(dir.path().join("elsewhere")));
        // An active profile that is gone falls back to the official one.
        c.active_profile = "nope".into();
        c.normalize();
        assert_eq!(c.active_profile, OFFICIAL_PROFILE_ID);
    }

    #[test]
    fn missing_files_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = AppConfig { sdcpp_dir: dir.path().join("sd"), ..AppConfig::default() };
        c.normalize();
        assert!(c.missing_files_error().unwrap().message.contains("sd-server"), "the engine first");
        std::fs::create_dir_all(c.engine_dir()).unwrap();
        std::fs::write(c.server_exe(), b"").unwrap();
        let mine = own_files(dir.path());
        c.set_user_files(mine.clone());
        assert_eq!(c.missing_files().len(), 3);
        let e = c.missing_files_error().unwrap();
        assert_eq!(e.code, ErrorCode::MissingModel);
        assert!(e.message.starts_with("Diffusion model not found") && e.message.ends_with("(and 2 more)"), "{}", e.message);
        touch_files(&mine);
        assert!(c.missing_files().is_empty() && c.missing_files_error().is_none());
    }

    #[test]
    fn larger_own_files_take_planning_memory() {
        use crate::catalog::{TEXT_ENCODER_Q8_0, TURBO_Q4_K};
        assert_eq!(extra_weights_mib(TURBO_Q4_K.size, 0, false), 0);
        assert_eq!(extra_weights_mib(TURBO_Q4_K.size / 2, 0, false), 0, "smaller files give nothing back");
        assert_eq!(extra_weights_mib(TURBO_Q4_K.size + (6 << 30), 0, false), 6 * 1024);
        assert_eq!(extra_weights_mib(0, TEXT_ENCODER_Q8_0.size, false), 0, "the text encoder sits in system RAM");
        assert!(extra_weights_mib(0, TEXT_ENCODER_Q8_0.size, true) > 2000, "unified memory: it shares the GPU's memory");
        // The official profile is what the budgets were measured with.
        assert_eq!(AppConfig::default().model_vram_extra_mib(true), 0);
    }

    #[test]
    fn defaults_match_spec() {
        let c = AppConfig::default();
        let p = c.profile();
        assert_eq!(p.id, OFFICIAL_PROFILE_ID);
        assert!(p.diffusion_model.starts_with(default_sdcpp_dir()));
        // A new install (no earlier model file in the folder) gets the Q4_K_M.
        let dir = tempfile::tempdir().unwrap();
        let mut fresh = AppConfig { sdcpp_dir: dir.path().to_path_buf(), ..AppConfig::default() };
        fresh.normalize();
        assert_eq!(fresh.profile().display_name, "Qwen-Image 2.1 Turbo Q4_K_M (official)");
        assert!(fresh.profile().diffusion_model.ends_with("qwen-image-2.1-turbo-Q4_K_M.gguf"));
        assert_eq!(c.hardware_preset, "16gb");
        assert_eq!(c.planning_vram_mib(Some(16303)), Some(16303));
        assert_eq!(c.device, "cuda0");
        assert_eq!(c.vram_reserve_gib, 1.0);
        assert!(c.flash_attention);
        assert!(!c.keep_server_running);
        assert!(c.validate().is_ok());
        assert_eq!(p.files().len(), 4);
        assert_eq!(c.upscale_tile_size, 0, "automatic");
        let default_model = if cfg!(target_os = "macos") { "lanczos" } else { "4x_NMKD-Superscale-SP_178000_G" };
        assert_eq!((c.upscaler_model.as_str(), c.upscale_blend, c.upscale_prescale), (default_model, 1.0, false));
        assert_eq!(c.upscalers_dir(), default_sdcpp_dir().join("models").join("upscalers"));
    }

    #[test]
    fn engine_choice_sets_folder_device_and_flags() {
        let mut c = AppConfig::default();
        c.gpu_backend = GpuBackend::Cuda;
        assert_eq!(c.engine_dir(), c.sdcpp_dir);
        assert_eq!(c.effective_device(), "cuda0");
        assert!(c.uses_sage_attention());
        c.sage_unsupported = true;
        assert!(!c.uses_sage_attention(), "pre-Ampere card");
        let saved: AppConfig = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(!saved.sage_unsupported, "detected per run, not read back");
        c.sage_unsupported = false;
        c.gpu_backend = GpuBackend::Vulkan;
        assert_eq!(c.engine_dir(), c.sdcpp_dir.join("engine-vulkan"));
        assert!(c.server_exe().starts_with(c.sdcpp_dir.join("engine-vulkan")));
        assert_eq!(c.effective_device(), "vulkan0", "a CUDA device name maps to the first Vulkan GPU");
        c.device = "Vulkan1".into();
        assert_eq!(c.effective_device(), "vulkan1");
        c.device = "vulkan".into();
        assert_eq!(c.effective_device(), "vulkan0");
        assert!(!c.uses_sage_attention(), "SageAttention is CUDA only");
        assert_eq!(GpuBackend::for_vendor("nvidia"), GpuBackend::Cuda);
        assert_eq!(GpuBackend::for_vendor("amd"), GpuBackend::Vulkan);
        assert_eq!(GpuBackend::for_vendor("apple"), GpuBackend::Metal);
        c.gpu_backend = GpuBackend::Metal;
        c.device = "cuda0".into();
        assert_eq!(c.effective_device(), "mtl0", "matches MTL0 in --list-devices");
        // Fork: no second GPU on a Mac.
        c.second_gpu = "mtl1".into();
        assert_eq!(c.helper_device(), None);
        assert_eq!(c.engine_dir(), c.sdcpp_dir.join("engine-metal"));
        assert!(!c.uses_sage_attention());
        // Configs written before the field existed keep this platform's engine.
        let old: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(old.gpu_backend, if cfg!(target_os = "macos") { GpuBackend::Metal } else { GpuBackend::Cuda });
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""gpuBackend":"metal""#));
    }

    #[test]
    fn official_profile_is_added_but_not_forced() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        let old = r#"{"schemaVersion":4,"sdcppDir":"D:\\sd","activeProfile":"uc","profiles":[{"id":"uc","displayName":"UC","diffusionModel":"D:\\sd\\uc.gguf"}]}"#;
        std::fs::write(&p, old).unwrap();
        let c = AppConfig::load_from(&p);
        assert_eq!(c.active_profile, "uc", "the user's choice stays active");
        let off = c.profiles.iter().find(|p| p.id == OFFICIAL_PROFILE_ID).unwrap();
        // Catalog paths are joined per component, so the separator is the platform's own.
        let sd = |f: &str| crate::catalog::join_rel(Path::new(r"D:\sd"), &format!("models/qwen21/{f}"));
        assert_eq!(off.diffusion_model, sd("qwen-image-2.1-turbo-Q4_K_M.gguf"));
        // Saved again, nothing is added twice.
        c.save_to(&p).unwrap();
        assert_eq!(AppConfig::load_from(&p).profiles.len(), 2 + EXTRA_CATALOG_PROFILES.len());
        // A file without profiles uses its own folder and preset.
        std::fs::write(&p, r#"{"sdcppDir":"D:\\sd","hardwarePreset":"24gb"}"#).unwrap();
        let c = AppConfig::load_from(&p);
        assert_eq!(c.profile().diffusion_model, sd("qwen-image-2.1-turbo-Q4_K_M.gguf"));
    }

    #[test]
    fn old_folders_move_to_the_new_name() {
        let base = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(base.path().join("QwenLocalStudio").join("inputs")).unwrap();
        std::fs::write(base.path().join("QwenLocalStudio").join("gallery.db"), b"db").unwrap();
        let d = migrate_dir(base.path(), "QwenLocalStudio", "KokonData");
        assert_eq!(d, base.path().join("KokonData"));
        assert!(d.join("gallery.db").is_file() && !base.path().join("QwenLocalStudio").exists());
        // Once moved, nothing happens again; a fresh install just gets the new name.
        assert_eq!(migrate_dir(base.path(), "QwenLocalStudio", "KokonData"), d);
        assert_eq!(migrate_dir(base.path(), "Missing", "New"), base.path().join("New"));
        // Model paths inside the moved folder follow it; others stay.
        let (old, new) = (base.path().join("QwenLocalStudio"), d.clone());
        let mut c = AppConfig::default();
        c.sdcpp_dir = old.join("sdcpp");
        c.apply_preset(crate::catalog::preset("16gb").unwrap());
        c.profiles.push(ModelProfile { id: "mine".into(), diffusion_model: PathBuf::from(r"C:\AI\sdcpp\x.gguf"), ..ModelProfile::default() });
        c.relocate_paths(&old, &new);
        assert_eq!(c.sdcpp_dir, new.join("sdcpp"));
        assert!(c.profile().diffusion_model.starts_with(new.join("sdcpp")));
        assert_eq!(c.profiles[1 + EXTRA_CATALOG_PROFILES.len()].diffusion_model, PathBuf::from(r"C:\AI\sdcpp\x.gguf"));
    }

    #[test]
    fn presets_switch_weights_and_keep_tuning() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = AppConfig { sdcpp_dir: dir.path().to_path_buf(), ..AppConfig::default() };
        c.profiles[0].recommended_settings.area_fast = 768 * 768;
        c.apply_preset(crate::catalog::preset("32gb").unwrap());
        let p = c.profile();
        assert!(p.diffusion_model.ends_with("qwen-image-2.1-turbo-Q4_K_M.gguf"), "4-bit Turbo on every preset");
        assert!(p.text_encoder.ends_with("Qwen3VL-8B-Instruct-Q8_0.gguf"));
        assert_eq!(p.display_name, "Qwen-Image 2.1 Turbo Q4_K_M (official)");
        assert_eq!(p.recommended_settings.area_fast, 768 * 768);
        assert_eq!((c.hardware_preset.as_str(), c.profiles.len()), ("32gb", 1 + EXTRA_CATALOG_PROFILES.len()));
        c.vram_override_mib = 12_288;
        assert_eq!(c.planning_vram_mib(Some(16303)), Some(12_288));
        assert!(c.validate().is_ok());
        c.vram_override_mib = 100;
        assert!(c.validate().is_err());
    }

    #[test]
    fn schema_8_migration() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        let old = r#"{"schemaVersion":7,"sdcppDir":"D:\\sd","upscalersDir":"E:\\esrgan","upscalerModel":"4x_NMKD-Superscale-SP_178000_G","upscaleTileSize":256}"#;
        std::fs::write(&p, old).unwrap();
        let c = AppConfig::load_from(&p);
        assert_eq!(c.schema_version, SCHEMA_VERSION);
        assert_eq!(c.upscale_tile_size, 0, "ESRGAN tile sizes reset to automatic");
        assert_eq!(c.upscalers_dir(), crate::catalog::join_rel(Path::new(r"D:\sd"), "models/upscalers"), "the custom folder is no longer used");
        assert_eq!(c.upscaler_model, "4x_NMKD-Superscale-SP_178000_G", "the model choice is kept");
        assert!(!serde_json::to_string(&c).unwrap().contains("upscalersDir"), "the folder key is dropped on save");
        std::fs::write(&p, r#"{"schemaVersion":7,"upscalerModel":"4x-UltraSharp"}"#).unwrap();
        assert_eq!(AppConfig::load_from(&p).upscaler_model, DEFAULT_UPSCALER, "0.9.0's default moves to the new one");
        // A tile size chosen after the change is kept.
        std::fs::write(&p, r#"{"schemaVersion":8,"upscaleTileSize":512}"#).unwrap();
        assert_eq!(AppConfig::load_from(&p).upscale_tile_size, 512);
    }

    #[test]
    fn idle_unload_default_moves_to_10() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        std::fs::write(&p, r#"{"schemaVersion":10,"idleUnloadMinutes":15}"#).unwrap();
        assert_eq!(AppConfig::load_from(&p).idle_unload_minutes, 10, "the old default moves");
        std::fs::write(&p, r#"{"schemaVersion":10,"idleUnloadMinutes":45}"#).unwrap();
        assert_eq!(AppConfig::load_from(&p).idle_unload_minutes, 45, "a value set by hand stays");
        std::fs::write(&p, r#"{"schemaVersion":10,"idleUnloadMinutes":0}"#).unwrap();
        assert_eq!(AppConfig::load_from(&p).idle_unload_minutes, 0, "turned off stays off");
        std::fs::write(&p, r#"{"schemaVersion":11,"idleUnloadMinutes":15}"#).unwrap();
        assert_eq!(AppConfig::load_from(&p).idle_unload_minutes, 15, "15 chosen after the change stays");
        assert_eq!(AppConfig::default().idle_unload_minutes, 10);
    }

    #[test]
    fn base_model_installs_move_to_turbo() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.json");
        let old = r#"{"schemaVersion":6,"sdcppDir":"D:\\sd","hardwarePreset":"24gb","activeProfile":"qwen-image-2.1","profiles":[
            {"id":"qwen-image-2.1","displayName":"Qwen-Image 2.1 Q8_0 (official)","diffusionModel":"D:\\sd\\models\\qwen21\\qwen-image-2.1-Q8_0.gguf","backendArgs":["--x"],
             "recommendedSettings":{"steps_fast":20,"steps_ultra":40,"cfg":1.0,"area_ultra":4194304,"area_fast":1048576}},
            {"id":"mine","diffusionModel":"D:\\sd\\mine.gguf","recommendedSettings":{"area_quality":1000000}}]}"#;
        std::fs::write(&p, old).unwrap();
        let c = AppConfig::load_from(&p);
        let off = c.profile();
        assert_eq!(off.diffusion_model, crate::catalog::join_rel(Path::new(r"D:\sd"), "models/qwen21/qwen-image-2.1-turbo-Q4_K_M.gguf"));
        assert_eq!(off.display_name, "Qwen-Image 2.1 Turbo Q4_K_M (official)");
        assert_eq!(off.backend_args, vec!["--x".to_string()], "launch flags stay");
        assert_eq!(off.recommended_settings, RecommendedSettings::default());
        let mine = c.profiles.iter().find(|p| p.id == "mine").unwrap();
        assert_eq!(mine.diffusion_model, PathBuf::from(r"D:\sd\mine.gguf"), "other profiles keep their model");
        assert_eq!(mine.recommended_settings, RecommendedSettings::default());
        assert_eq!(c.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn upscaler_file_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = AppConfig::default();
        c.sdcpp_dir = dir.path().to_path_buf();
        c.upscaler_model = UPSCALER_CHOICES[0].0.into(); // the PC default (Macs: Lanczos)
        assert!(c.upscaler_file().is_none());
        std::fs::create_dir_all(c.upscalers_dir()).unwrap();
        let f = c.upscalers_dir().join("4xNomos2_hq_mosr.pth");
        std::fs::write(&f, b"partial").unwrap();
        assert!(c.upscaler_file().is_none(), "a partial file is not installed");
        std::fs::File::create(&f).unwrap().set_len(crate::catalog::UPSCALER.size).unwrap();
        assert_eq!(c.upscaler().unwrap(), ("4xNomos2_hq_mosr".to_string(), f.clone()), "the chosen model is missing: the bundled MoSR runs");
        let ss = c.upscalers_dir().join("4x_NMKD-Superscale-SP_178000_G.pth");
        std::fs::write(&ss, b"x").unwrap();
        assert_eq!(c.upscaler().unwrap(), ("4x_NMKD-Superscale-SP_178000_G".to_string(), ss));
        c.upscaler_model = "4xNomos2_hq_mosr".into();
        assert_eq!(c.upscaler_file().unwrap(), f);
        c.upscaler_model = LANCZOS.into();
        assert_eq!(c.upscaler(), None, "a plain resize, even with models installed");
        c.upscale_blend = 1.5;
        assert!(c.validate().is_err());
        // Older config files without the new fields keep loading with defaults.
        let old: AppConfig = serde_json::from_str(r#"{"serverPort": 41000, "vaeTileSize": 512}"#).unwrap();
        assert_eq!(old.profile().recommended_settings.area_quality, 2048 * 2048);
    }

    #[test]
    fn eight_gb_preset_reserves_more_vram() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let load = |json: &str| {
            std::fs::write(&path, json).unwrap();
            AppConfig::load_from(&path).vram_reserve_gib
        };
        assert_eq!(load(r#"{"schemaVersion": 9, "hardwarePreset": "8gb", "vramReserveGib": 1.0}"#), 1.5);
        assert_eq!(load(r#"{"schemaVersion": 9, "hardwarePreset": "8gb", "vramReserveGib": 2.0}"#), 2.0, "set by hand");
        assert_eq!(load(r#"{"schemaVersion": 9, "hardwarePreset": "16gb", "vramReserveGib": 1.0}"#), 1.0);
        assert_eq!(load(r#"{"schemaVersion": 10, "hardwarePreset": "8gb", "vramReserveGib": 1.0}"#), 1.0, "chosen after the migration");
        let mut c = AppConfig::default();
        c.apply_preset(crate::catalog::preset("8gb").unwrap());
        assert_eq!(c.vram_reserve_gib, 1.5);
        c.apply_preset(crate::catalog::preset("12gb").unwrap());
        assert_eq!(c.vram_reserve_gib, 1.0);
    }

    #[test]
    fn roundtrip_and_partial_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut c = AppConfig::default();
        c.server_port = 40000;
        c.ui = serde_json::json!({"quality": "fast"});
        c.save_to(&path).unwrap();
        assert_eq!(AppConfig::load_from(&path), c);
        std::fs::write(&path, r#"{"serverPort": 41000}"#).unwrap();
        let p = AppConfig::load_from(&path);
        assert_eq!(p.server_port, 41000);
        assert_eq!(p.profiles.len(), 1 + EXTRA_CATALOG_PROFILES.len(), "the official and the extra catalog profiles");
        std::fs::write(&path, "\u{feff}{\"serverPort\": 42000}").unwrap();
        assert_eq!(AppConfig::load_from(&path).server_port, 42000, "UTF-8 BOM accepted");
        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
        assert!(path.with_extension("json.invalid").exists());
    }

    #[test]
    fn validation() {
        let mut c = AppConfig::default();
        c.service_port = c.server_port;
        assert!(c.validate().is_err());
        let mut c = AppConfig::default();
        c.remote_port = c.service_port;
        assert!(c.validate().is_err());
        let mut c = AppConfig::default();
        c.device = "cuda0; rm".into();
        assert!(c.validate().is_err());
    }

    /// A 0.10.2 config file (no network fields) loads with access from other devices off.
    #[test]
    fn config_from_0_10_2_keeps_network_access_off() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let old = r#"{"schemaVersion": 10, "serverPort": 39150, "servicePort": 39151, "setupComplete": true,
            "hardwarePreset": "16gb", "outputDir": "/home/me/Pictures/Kokon", "ui": {"quality": "balanced"}}"#;
        std::fs::write(&path, old).unwrap();
        let c = AppConfig::load_from(&path);
        assert!(!c.remote_access);
        assert_eq!(c.remote_port, DEFAULT_REMOTE_PORT);
        assert!(c.setup_complete);
        assert_eq!(c.output_dir, PathBuf::from("/home/me/Pictures/Kokon"));
        assert_eq!(c.ui["quality"], "balanced");
        assert!(c.validate().is_ok());
    }

    #[test]
    fn browser_saves_keep_the_computers_settings() {
        let current = AppConfig { remote_access: true, extra_server_args: vec!["--x".into()], ..AppConfig::default() };
        let mut sent = current.clone();
        sent.sdcpp_dir = PathBuf::from("/tmp/evil");
        sent.output_dir = PathBuf::from("/etc");
        sent.extra_server_args = vec!["--rpc".into()];
        sent.profiles[0].diffusion_model = PathBuf::from("/etc/passwd");
        sent.service_port = 40000;
        sent.remote_access = false;
        sent.remote_port = 40001;
        sent.flash_attention = !current.flash_attention;
        sent.keep_computer_settings(&current);
        let mut expected = current.clone();
        expected.flash_attention = sent.flash_attention;
        assert_eq!(sent, expected, "only the app setting changed");
    }
    #[test]
    fn minimax_h3_is_refused_on_vulkan() {
        let mut c = AppConfig::default();
        c.active_profile = MINIMAX_H3_PROFILE_ID.into();
        c.gpu_backend = GpuBackend::Cuda;
        assert!(c.engine_error().is_none());
        c.gpu_backend = GpuBackend::Vulkan;
        assert!(c.engine_error().is_some_and(|e| e.message.contains("Vulkan")));
        c.active_profile = OFFICIAL_PROFILE_ID.into();
        assert!(c.engine_error().is_none());
    }


    #[test]
    fn gemma_writes_only_when_chosen_and_installed() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig { sdcpp_dir: dir.path().to_path_buf(), ..AppConfig::default() };
        assert_eq!(cfg.prompt_plus_writer, PromptPlusWriter::Builtin, "off by default");
        cfg.prompt_plus_writer = PromptPlusWriter::Gemma4;
        assert!(!cfg.gemma_writer_ready(), "nothing downloaded yet");
        // Every file there (sparse files of the right size, the engine marked with its release).
        for d in crate::catalog::writer_downloads(cfg.gpu_backend) {
            if d.is_zip() {
                for p in d.provides {
                    let f = crate::catalog::join_rel(dir.path(), p);
                    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                    std::fs::write(f, b"x").unwrap();
                }
                d.write_tag(dir.path()).unwrap();
            } else {
                let f = d.path(dir.path());
                std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                std::fs::File::create(f).unwrap().set_len(d.size).unwrap();
            }
        }
        assert!(cfg.gemma_writer_ready());
        cfg.prompt_plus_writer = PromptPlusWriter::Builtin;
        assert!(!cfg.gemma_writer_ready(), "installed but not chosen");
        // Saved and read back as the UI sends it.
        let v = serde_json::to_value(AppConfig { prompt_plus_writer: PromptPlusWriter::Gemma4, ..AppConfig::default() }).unwrap();
        assert_eq!(v["promptPlusWriter"], "gemma4");
    }
}
