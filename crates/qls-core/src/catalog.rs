//! What the first-run wizard installs: the stable-diffusion.cpp build the app was verified
//! with, the official Qwen-Image 2.1 Turbo weights, and the VRAM presets that choose between them.
//!
//! Every file is pinned by URL, size and SHA-256 (from the Hugging Face / GitHub APIs,
//! 2026-10-08; engines and upscaler 2026-10-12). If a link moves, the wizard reports it and
//! asks the user to download the file by hand from `page` and to open an issue at [`ISSUES_URL`].

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::{GpuBackend, TextEncoderPlacement};

/// Where users report broken download links: Kokon Modal's own tracker, so reports about the fork
/// do not land with the original Kokon.
pub const ISSUES_URL: &str = "https://github.com/sebmue78/kokon-modal/issues/new";

/// Folder under the stable-diffusion.cpp folder that holds the Qwen weights.
pub const MODEL_SUBDIR: &str = "models/qwen21";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    /// stable-diffusion.cpp binaries (a zip extracted into the folder).
    Engine,
    Model,
}

/// Release of the engine builds below. Written into [`ENGINE_MARKER`] after extraction, so an
/// engine of another release (files present, marker missing or different) is updated. A newer
/// release published in the engine manifest replaces these at runtime ([`engine_tag`]).
pub const ENGINE_TAG: &str = "kokon-1178-cb69469";
/// Kokon Modal's stable-diffusion.cpp fork: its own engine builds since 1.0 (upstream plus Kokon's
/// patches, `.github/workflows/kokon.yml` on branch `kokon-next`). Manifest releases must come from here.
pub const ENGINE_REPO: &str = "https://github.com/sebmue78/stable-diffusion.cpp";
/// File in an engine's folder naming the release it was extracted from.
pub const ENGINE_MARKER: &str = "kokon-engine.txt";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Download {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: FileKind,
    pub url: &'static str,
    /// Tried in order when `url` fails for good (moved link, refused, changed file).
    pub fallback_urls: &'static [&'static str],
    /// Page where the file can be downloaded by hand when `url` stops working.
    pub page: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// Destination relative to the stable-diffusion.cpp folder (for a zip: the archive path,
    /// extracted into its own folder and then deleted).
    pub dest: &'static str,
    /// Files a zip provides (relative to the stable-diffusion.cpp folder); their presence
    /// means it is installed.
    pub provides: &'static [&'static str],
    /// For an engine zip: the release its folder must be marked with ([`ENGINE_MARKER`]).
    pub engine_tag: Option<&'static str>,
}

/// `base` + a catalog path written with `/`, as native components. An absolute path (a model
/// downloaded into a folder of the user's, [`Download::at`]) is used as is.
pub fn join_rel(base: &Path, rel: &str) -> PathBuf {
    if Path::new(rel).is_absolute() {
        return PathBuf::from(rel);
    }
    rel.split('/').filter(|c| !c.is_empty()).fold(base.to_path_buf(), |p, c| p.join(c))
}

impl Download {
    pub fn is_zip(&self) -> bool {
        !self.provides.is_empty()
    }

    pub fn path(&self, sdcpp_dir: &Path) -> PathBuf {
        join_rel(sdcpp_dir, self.dest)
    }

    /// The file name it is saved under.
    pub fn file_name(&self) -> &'static str {
        self.dest.rsplit('/').next().unwrap_or(self.dest)
    }

    /// The same file, saved at `path` (anywhere) instead of the stable-diffusion.cpp folder.
    pub fn at(self, path: &Path) -> Download {
        Download { dest: Box::leak(path.to_string_lossy().into_owned().into_boxed_str()), ..self }
    }

    /// Every URL to try, in order.
    pub fn urls(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.url).chain(self.fallback_urls.iter().copied())
    }

    /// Fork: the downloaded file is converted into `dest` ([`crate::int8_gguf`]): the name it is
    /// downloaded under (the URL's), next to `dest`. `size` and `sha256` are the download's.
    pub fn converted_from(&self) -> Option<&'static str> {
        CONVERTED.contains(&self.id).then(|| self.url.rsplit('/').next().unwrap_or(self.url))
    }

    /// Where the download itself is saved: `dest`, or the file a converted download is made from.
    pub fn download_path(&self, sdcpp_dir: &Path) -> PathBuf {
        let dest = self.path(sdcpp_dir);
        match self.converted_from() {
            Some(name) => dest.with_file_name(name),
            None => dest,
        }
    }

    /// Fork: the temporary file a conversion writes before it is renamed to `dest`.
    pub fn convert_tmp_path(&self, sdcpp_dir: &Path) -> PathBuf {
        let mut s = self.path(sdcpp_dir).into_os_string();
        s.push(".converting");
        PathBuf::from(s)
    }

    /// Installed: a zip's files exist (an engine's folder also carries its release marker), or
    /// the file exists with the expected size. The hash is checked after every download; a
    /// size match is enough for files already on disk. A converted file only appears under its
    /// name when its conversion is complete, so its presence is enough.
    pub fn is_present(&self, sdcpp_dir: &Path) -> bool {
        if self.converted_from().is_some() {
            return std::fs::metadata(self.path(sdcpp_dir)).map(|m| m.is_file() && m.len() > 0).unwrap_or(false);
        }
        if self.is_zip() {
            let files = self.provides.iter().all(|f| join_rel(sdcpp_dir, f).is_file());
            return files && self.engine_tag.is_none_or(|t| self.installed_tag(sdcpp_dir).as_deref() == Some(t));
        }
        std::fs::metadata(self.path(sdcpp_dir)).map(|m| m.is_file() && m.len() == self.size).unwrap_or(false)
    }

    /// The release an engine folder is marked with, if any.
    pub fn installed_tag(&self, sdcpp_dir: &Path) -> Option<String> {
        std::fs::read_to_string(zip_dir(self, sdcpp_dir).join(ENGINE_MARKER)).ok().map(|s| s.trim().to_string())
    }

    /// Marks an extracted engine with its release.
    pub fn write_tag(&self, sdcpp_dir: &Path) -> std::io::Result<()> {
        match self.engine_tag {
            Some(t) => std::fs::write(zip_dir(self, sdcpp_dir).join(ENGINE_MARKER), t),
            None => Ok(()),
        }
    }
}

/// Kokon Modal's engine release: every engine is built from branch `kokon-next` of Kokon Modal's
/// stable-diffusion.cpp fork ([`ENGINE_REPO`]: upstream of late November 2026 plus Kokon's patches
/// for the prompt enhancer's text generation and Kokon's fixes) by `.github/workflows/kokon.yml`,
/// with upstream's flags otherwise. CUDA builds use CUDA graphs. Linux builds on Ubuntu 22.04
/// (smoke-tested on Ubuntu 22.04/24.04, Debian 12, Fedora 40/42); macOS for 15.0, universal, built
/// on GitHub's Intel Macs (the Apple Silicon runners were not available to the fork).
/// Sizes and SHA-256 from GitHub's asset digests.
const KOKON_RELEASE: &str = "https://github.com/sebmue78/stable-diffusion.cpp/releases/tag/kokon-1178-cb69469";
/// Upstream release the Windows CUDA runtime comes from (CUDA 12.8.1, the version the engines
/// are built with).
#[cfg(not(target_os = "linux"))]
const SDCPP_UPSTREAM_RELEASE: &str = "https://github.com/leejet/stable-diffusion.cpp/releases/tag/master-929-3f8527a";
/// Release the Linux CUDA runtime comes from (CUDA 12.8).
#[cfg(target_os = "linux")]
const KOKON_LINUX_RELEASE: &str = "https://github.com/GabrieleLozupone/stable-diffusion.cpp/releases/tag/kokon-linux-1d0a58a";

/// CUDA 12 build; it runs on GTX 10xx to RTX 50xx.
#[cfg(not(target_os = "linux"))]
pub const ENGINE_CUDA: Download = Download {
    id: "engine_cuda",
    label: "stable-diffusion.cpp (CUDA 12)",
    kind: FileKind::Engine,
    url: "https://github.com/sebmue78/stable-diffusion.cpp/releases/download/kokon-1178-cb69469/sd-kokon-cb69469-bin-win-cuda12-x64.zip",
    fallback_urls: &[],
    page: KOKON_RELEASE,
    size: WIN_CUDA_SIZE,
    sha256: WIN_CUDA_SHA256,
    dest: "sd-kokon-cb69469-bin-win-cuda12-x64.zip",
    provides: &["sd-server.exe", "stable-diffusion.dll", "ggml-cuda.dll"],
    engine_tag: Some(ENGINE_TAG),
};

/// CUDA 12.8.1, unchanged since the upstream release: no marker, never downloaded again.
#[cfg(not(target_os = "linux"))]
pub const CUDA_RUNTIME: Download = Download {
    id: "cuda_runtime",
    label: "CUDA 12 runtime (cuBLAS)",
    kind: FileKind::Engine,
    url: "https://github.com/leejet/stable-diffusion.cpp/releases/download/master-929-3f8527a/cudart-sd-bin-win-cu12-x64.zip",
    fallback_urls: &[],
    page: SDCPP_UPSTREAM_RELEASE,
    size: 563_452_046,
    sha256: "fe20366827d357c00797eebb58244dddab7fd9a348d70090c3871004c320f38d",
    dest: "cudart-sd-bin-win-cu12-x64.zip",
    provides: &["cudart64_12.dll", "cublas64_12.dll", "cublasLt64_12.dll"],
    engine_tag: None,
};

/// Same commit, Vulkan build: AMD, Intel and NVIDIA cards through the GPU driver's Vulkan
/// runtime (nothing else to install). Kept in its own folder so it can sit next to the
/// CUDA build.
#[cfg(not(target_os = "linux"))]
pub const ENGINE_VULKAN: Download = Download {
    id: "engine_vulkan",
    label: "stable-diffusion.cpp (Vulkan)",
    kind: FileKind::Engine,
    url: "https://github.com/sebmue78/stable-diffusion.cpp/releases/download/kokon-1178-cb69469/sd-kokon-cb69469-bin-win-vulkan-x64.zip",
    fallback_urls: &[],
    page: KOKON_RELEASE,
    size: WIN_VULKAN_SIZE,
    sha256: WIN_VULKAN_SHA256,
    dest: "engine-vulkan/sd-kokon-cb69469-bin-win-vulkan-x64.zip",
    provides: &["engine-vulkan/sd-server.exe", "engine-vulkan/stable-diffusion.dll", "engine-vulkan/ggml-vulkan.dll"],
    engine_tag: Some(ENGINE_TAG),
};

/// Linux builds (upstream's Linux zips need glibc 2.38 and have no CUDA variant). The libraries
/// find each other and the CUDA runtime next to them (RPATH `$ORIGIN`).
#[cfg(target_os = "linux")]
pub const ENGINE_CUDA: Download = Download {
    id: "engine_cuda",
    label: "stable-diffusion.cpp (CUDA 12)",
    kind: FileKind::Engine,
    url: "https://github.com/sebmue78/stable-diffusion.cpp/releases/download/kokon-1178-cb69469/sd-kokon-cb69469-bin-Linux-Ubuntu-22.04-x86_64-cuda12.zip",
    fallback_urls: &[],
    page: KOKON_RELEASE,
    size: LINUX_CUDA_SIZE,
    sha256: LINUX_CUDA_SHA256,
    dest: "sd-kokon-cb69469-bin-Linux-Ubuntu-22.04-x86_64-cuda12.zip",
    provides: &["sd-server", "libstable-diffusion.so", "libggml-cuda.so"],
    engine_tag: Some(ENGINE_TAG),
};

/// CUDA 12.8 runtime libraries (NVIDIA redistributables), next to the CUDA engine. Unchanged
/// since kokon-linux-1d0a58a: no marker, never downloaded again.
#[cfg(target_os = "linux")]
pub const CUDA_RUNTIME: Download = Download {
    id: "cuda_runtime",
    label: "CUDA 12 runtime (cuBLAS)",
    kind: FileKind::Engine,
    url: "https://github.com/GabrieleLozupone/stable-diffusion.cpp/releases/download/kokon-linux-1d0a58a/cudart-sd-bin-linux-cu12-x64.zip",
    fallback_urls: &[],
    page: KOKON_LINUX_RELEASE,
    size: 593_744_419,
    sha256: "5b05f377ed203691ad22b471697efccd5c304ee0c6cc6f06c1acabcaa121f097",
    dest: "cudart-sd-bin-linux-cu12-x64.zip",
    provides: &["libcudart.so.12", "libcublas.so.12", "libcublasLt.so.12"],
    engine_tag: None,
};

#[cfg(target_os = "linux")]
pub const ENGINE_VULKAN: Download = Download {
    id: "engine_vulkan",
    label: "stable-diffusion.cpp (Vulkan)",
    kind: FileKind::Engine,
    url: "https://github.com/sebmue78/stable-diffusion.cpp/releases/download/kokon-1178-cb69469/sd-kokon-cb69469-bin-Linux-Ubuntu-22.04-x86_64-vulkan.zip",
    fallback_urls: &[],
    page: KOKON_RELEASE,
    size: LINUX_VULKAN_SIZE,
    sha256: LINUX_VULKAN_SHA256,
    dest: "engine-vulkan/sd-kokon-cb69469-bin-Linux-Ubuntu-22.04-x86_64-vulkan.zip",
    provides: &["engine-vulkan/sd-server", "engine-vulkan/libstable-diffusion.so", "engine-vulkan/libggml-vulkan.so"],
    engine_tag: Some(ENGINE_TAG),
};

/// macOS 15+, universal binary with the Metal shaders embedded. Ad-hoc signed; downloaded by the
/// app (not a browser) it gets no quarantine flag.
pub const ENGINE_METAL: Download = Download {
    id: "engine_metal",
    label: "stable-diffusion.cpp (Metal)",
    kind: FileKind::Engine,
    url: "https://github.com/sebmue78/stable-diffusion.cpp/releases/download/kokon-1178-cb69469/sd-kokon-cb69469-bin-Darwin-macOS-15.0-universal.zip",
    fallback_urls: &[],
    page: KOKON_RELEASE,
    size: MACOS_METAL_SIZE,
    sha256: MACOS_METAL_SHA256,
    dest: "engine-metal/sd-kokon-cb69469-bin-Darwin-macOS-15.0-universal.zip",
    provides: &["engine-metal/sd-server", "engine-metal/libstable-diffusion.dylib"],
    engine_tag: Some(ENGINE_TAG),
};

// From the kokon-1178-cb69469 release (GitHub asset digests, run 48500445715).
#[cfg(not(target_os = "linux"))]
const WIN_CUDA_SIZE: u64 = 428_231_911;
#[cfg(not(target_os = "linux"))]
const WIN_CUDA_SHA256: &str = "2009b990a68b352fad000175de1ac12ee8c832e4658e10ae7a4c93442e1b8891";
#[cfg(not(target_os = "linux"))]
const WIN_VULKAN_SIZE: u64 = 31_244_632;
#[cfg(not(target_os = "linux"))]
const WIN_VULKAN_SHA256: &str = "0096dc8cc5381c88a79b36d225b800865d3f8e90c6ba122a2d22f0903ef8e232";
#[cfg(target_os = "linux")]
const LINUX_CUDA_SIZE: u64 = 439_865_398;
#[cfg(target_os = "linux")]
const LINUX_CUDA_SHA256: &str = "e0b20df01ac4f3187415ca91816e498b357ffda981945f2ef201e8b9279a9e96";
#[cfg(target_os = "linux")]
const LINUX_VULKAN_SIZE: u64 = 41_979_132;
#[cfg(target_os = "linux")]
const LINUX_VULKAN_SHA256: &str = "584233d079d7617c7e70928b1e88d52c2821d271c07fca07503045654e31de5a";
const MACOS_METAL_SIZE: u64 = 43_222_745;
const MACOS_METAL_SHA256: &str = "83a1997e3a8a7ddaedcd56669f1561c777e665c22377e5ee3a2ce7ca7e3ac37f";

/// The engine files of a backend, in download order: the engine manifest's release when one
/// newer than the built-in pins was applied ([`apply_engine_release`]), else the pins.
pub fn engine_downloads(backend: GpuBackend) -> Vec<Download> {
    let o = *ENGINE_OVERRIDE.read().unwrap();
    let (cuda, vulkan, metal) = o.map(|r| (r.cuda, r.vulkan, r.metal)).unwrap_or((ENGINE_CUDA, ENGINE_VULKAN, ENGINE_METAL));
    match backend {
        GpuBackend::Cuda => vec![cuda, CUDA_RUNTIME],
        GpuBackend::Vulkan => vec![vulkan],
        GpuBackend::Metal => vec![metal],
    }
}

/// The engine release the app wants installed: the manifest's, or [`ENGINE_TAG`].
pub fn engine_tag() -> &'static str {
    ENGINE_OVERRIDE.read().unwrap().map(|r| r.tag).unwrap_or(ENGINE_TAG)
}

#[derive(Debug, Clone, Copy)]
struct EngineRelease {
    tag: &'static str,
    cuda: Download,
    vulkan: Download,
    metal: Download,
}

static ENGINE_OVERRIDE: std::sync::RwLock<Option<EngineRelease>> = std::sync::RwLock::new(None);

/// Tests that change or depend on the engine override take this lock.
#[cfg(test)]
pub(crate) static ENGINE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// One engine build in the manifest.
#[derive(Debug, Clone, PartialEq, serde::Deserialize, Serialize)]
pub struct ManifestAsset {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// A release of Kokon's engines (`kokon-<n>-<commit>` in Kokon's stable-diffusion.cpp fork).
#[derive(Debug, Clone, PartialEq, serde::Deserialize, Serialize)]
pub struct KokonEngines {
    pub tag: String,
    /// Oldest app version the release works with (older apps ignore it).
    pub min_app: String,
    pub win_cuda: ManifestAsset,
    pub win_vulkan: ManifestAsset,
    pub linux_cuda: ManifestAsset,
    pub linux_vulkan: ManifestAsset,
    pub macos: ManifestAsset,
}

/// `engine.json` in the Kokon repository: the newest engine release tested with Kokon. Lets a
/// tested engine reach users without an app release. Apps from 0.10 read only the `kokon` entry;
/// the file's other keys (an upstream release) serve apps up to 0.9.4, which ignore this one.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize, Serialize)]
pub struct EngineManifest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kokon: Option<KokonEngines>,
}

/// Build number of a Kokon engine release tag (`kokon-1013-1814814` -> 1013).
pub fn release_number(tag: &str) -> Option<u32> {
    tag.strip_prefix("kokon-")?.split('-').next()?.parse().ok()
}

fn version_tuple(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-']).map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next().flatten().unwrap_or(0)))
}

/// Uses the manifest's Kokon release as the engine release when it is valid, meant for
/// `app_version`, and newer than the built-in pins (an app update that pins a newer engine is
/// never downgraded by an old manifest). Returns whether it is now in use.
pub fn apply_engine_release(m: &EngineManifest, app_version: &str) -> Result<bool, String> {
    let Some(k) = &m.kokon else {
        *ENGINE_OVERRIDE.write().unwrap() = None;
        return Ok(false);
    };
    let (Some(n), Some(builtin)) = (release_number(&k.tag), release_number(ENGINE_TAG)) else {
        return Err(format!("not a Kokon engine release tag: {}", k.tag));
    };
    if version_tuple(app_version) < version_tuple(&k.min_app) || version_tuple(&k.min_app).is_none() {
        return Ok(false);
    }
    if n <= builtin {
        *ENGINE_OVERRIDE.write().unwrap() = None;
        return Ok(false);
    }
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let tag = leak(k.tag.clone());
    let commit = k.tag.rsplit('-').next().unwrap_or_default();
    let release = format!("{ENGINE_REPO}/releases/download/{}/", k.tag);
    let page = leak(format!("{ENGINE_REPO}/releases/tag/{}", k.tag));
    let prefix = format!("sd-kokon-{commit}-bin-");
    let build = |a: &ManifestAsset, base: Download, folder: &str| -> Result<Download, String> {
        let file = a
            .url
            .strip_prefix(&release)
            .filter(|f| f.starts_with(&prefix) && f.ends_with(".zip") && !f.contains(['/', '\\']))
            .ok_or_else(|| format!("unexpected engine URL: {}", a.url))?;
        if a.sha256.len() != 64 || !a.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) || a.size == 0 {
            return Err(format!("bad size or SHA-256 for {}", a.url));
        }
        Ok(Download { url: leak(a.url.clone()), page, size: a.size, sha256: leak(a.sha256.clone()), dest: leak(format!("{folder}{file}")), engine_tag: Some(tag), ..base })
    };
    // Every build is checked, whatever the platform: a manifest is good or ignored as a whole.
    let win = (build(&k.win_cuda, ENGINE_CUDA, "")?, build(&k.win_vulkan, ENGINE_VULKAN, "engine-vulkan/")?);
    let linux = (build(&k.linux_cuda, ENGINE_CUDA, "")?, build(&k.linux_vulkan, ENGINE_VULKAN, "engine-vulkan/")?);
    let metal = build(&k.macos, ENGINE_METAL, "engine-metal/")?;
    let (cuda, vulkan) = if cfg!(target_os = "linux") { linux } else { win };
    *ENGINE_OVERRIDE.write().unwrap() = Some(EngineRelease { tag, cuda, vulkan, metal });
    Ok(true)
}

const QWEN_TE: &str = "https://huggingface.co/Qwen/Qwen3-VL-8B-Instruct-GGUF/tree/main";

/// The image model: Qwen's official 8-step distilled Qwen-Image 2.1 (Qwen/Qwen-Image-2.1-Turbo,
/// Qwen Research License like the base model), as unsloth's GGUF. Same-seed A/B on an RTX 5070 Ti
/// (2026-10-10): ~2x faster than the 20-step base model at equal quality, faithful edits. The
/// base Qwen-Image 2.1 weights were dropped on 2026-10-09. Every preset uses this 4-bit file
/// (0.11.1): a tie with the Q4_K below on a same-seed vote (2026-10-25, RTX 5070 Ti, ~6 % slower
/// per job there), from a widely used source, and the file the Mac engine is checked against.
pub const TURBO_Q4_K_M: Download = Download {
    id: "turbo_q4_k_m",
    label: "Qwen-Image 2.1 Turbo Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/Qwen-Image-2.1-Turbo-GGUF/resolve/main/qwen-image-2.1-turbo-Q4_K_M.gguf",
    fallback_urls: &[],
    page: "https://huggingface.co/unsloth/Qwen-Image-2.1-Turbo-GGUF",
    size: 4_199_565_120,
    sha256: "8940e8b522af886e0c0f5afddf720e82dd223cb9a43580b5f61c4d740452ac20",
    dest: "models/qwen21/qwen-image-2.1-turbo-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

/// Fork: the same model in full 16-bit precision (unsloth's F16 GGUF of Qwen/Qwen-Image-2.1-Turbo's
/// bf16 weights, same repository as the 4-bit file): no quantization loss, for cards with room for
/// it (14.2 GB). The model menu's "Qwen-Image 2.1 · 16-bit" (`ModelProfile::qwen21_f16`).
pub const TURBO_F16: Download = Download {
    id: "turbo_f16",
    label: "Qwen-Image 2.1 Turbo F16",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/Qwen-Image-2.1-Turbo-GGUF/resolve/main/qwen-image-2.1-turbo-F16.gguf",
    fallback_urls: &[],
    page: "https://huggingface.co/unsloth/Qwen-Image-2.1-Turbo-GGUF",
    size: 14_230_275_904,
    sha256: "4f2241cb2cccb6ce874ebcdd99138a10f96da9c40e4ff1ea0560111511e3e80f",
    dest: "models/qwen21/qwen-image-2.1-turbo-F16.gguf",
    provides: &[],
    engine_tag: None,
};

// ---------------------------------------------------------------------------------------
// Fork: Qwen-Image 2.1 Uncensored Omni (chatrlabs), pinned from the Hugging Face API on 2026-11-23.
// Qwen Research License (non-commercial). Its GGUFs keep Diffusers' split MLP layout, which sd.cpp
// reads as is; text encoder, vision projector and VAE are Qwen-Image 2.1's files.
// ---------------------------------------------------------------------------------------

const OMNI_PAGE: &str = "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-Quantized";

pub const OMNI_Q4_K_M: Download = Download {
    id: "omni_q4_k_m",
    label: "Qwen-Image 2.1 Uncensored Omni Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-Quantized/resolve/af0343c259513913de8056af85819c70f627d681/qwen-image-2.1-step90000-Q4_K_M.gguf",
    fallback_urls: &[],
    page: OMNI_PAGE,
    size: 4_474_346_272,
    sha256: "05be65dea694885d0e81e783b172e68cf8d6a36a1143f778138df31f0cc81c3d",
    dest: "models/qwen21-omni/qwen-image-2.1-omni-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

pub const OMNI_Q8_0: Download = Download {
    id: "omni_q8_0",
    label: "Qwen-Image 2.1 Uncensored Omni Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-Quantized/resolve/af0343c259513913de8056af85819c70f627d681/qwen-image-2.1-step90000-Q8_0.gguf",
    fallback_urls: &[],
    page: OMNI_PAGE,
    size: 7_687_183_136,
    sha256: "58ab4d7baaa58ad7bdda18e6aafc22eebce1f494932d08c34667b88ab4fee5ca",
    dest: "models/qwen21-omni/qwen-image-2.1-omni-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// chatrlabs' Turbo LoRA for Omni: 8 steps without CFG instead of 35 at CFG 5. Downloaded with the
/// model and added to the LoRA library on (`OMNI_TURBO_STEPS`), so Omni is fast from the start.
pub const OMNI_TURBO_LORA: Download = Download {
    id: "omni_turbo_lora",
    label: "Qwen-Image 2.1 Uncensored Omni Turbo LoRA",
    kind: FileKind::Model,
    url: "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-LoRA-v0.1/resolve/04651bc83877565575c7da47e470696c3d5f43fa/chatrlabs-omni-turbo-8step-fp32.safetensors",
    fallback_urls: &[],
    page: OMNI_TURBO_PAGE,
    size: 671_148_320,
    sha256: "77e8863bed85e7baebd31e242810a708e11071674e42b7c21b0ff9c88cd94b43",
    dest: "models/qwen21-omni/chatrlabs-omni-turbo-8step-fp32.safetensors",
    provides: &[],
    engine_tag: None,
};

/// The Turbo LoRA's page (its link in the LoRA library, for "Suggest settings").
pub const OMNI_TURBO_PAGE: &str = "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-LoRA-v0.1";
/// The Turbo LoRA's settings (its model card): 8 steps, CFG 1, strength 1.
pub const OMNI_TURBO_STEPS: u32 = 8;

/// Omni's image model for a hardware preset: Q8_0 where the Turbo text encoder is 8-bit too
/// (cards with 14 GB+, like FLUX.3), else Q4_K_M (Qwen-Image 2.1 Turbo's own quantization).
pub fn omni_files(p: &Preset) -> Download {
    if p.min_vram_mib >= 14 * 1024 { OMNI_Q8_0 } else { OMNI_Q4_K_M }
}

/// The Omni files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const OMNI_DOWNLOADS: &[Download] = &[OMNI_Q4_K_M, OMNI_Q8_0];

/// The image model installed up to 0.11.0 (DogukanUrker's GGUF conversion, made with
/// stable-diffusion.cpp). Kept while its owner has not chosen the Q4_K_M ([`official_dit`]);
/// deleted once they have ([`unused_old_dit`]).
pub const TURBO_Q4_K: Download = Download {
    id: "turbo_q4_k",
    label: "Qwen-Image 2.1 Turbo Q4_K",
    kind: FileKind::Model,
    url: "https://huggingface.co/DogukanUrker/Qwen-Image-2.1-Turbo-GGUF/resolve/main/qwen-image-2.1-turbo-Q4_K.gguf",
    fallback_urls: &[],
    page: "https://huggingface.co/DogukanUrker/Qwen-Image-2.1-Turbo-GGUF",
    size: 4_050_916_384,
    sha256: "f8d5611b495848b632f8ae14dc7da6525fe2796eb80998f8dee5e04d0a2f69eb",
    dest: "models/qwen21/qwen-image-2.1-turbo-Q4_K.gguf",
    provides: &[],
    engine_tag: None,
};

/// The image model the official files of preset `p` use in `sdcpp_dir`: the preset's once it is
/// there, else the Q4_K of an earlier install (its owner has not accepted the new one), else the
/// preset's to download. Like [`official_vae`], nothing here downloads it uninvited.
pub fn official_dit(p: &Preset, sdcpp_dir: &Path) -> Download {
    if p.diffusion.id == TURBO_Q4_K_M.id && !TURBO_Q4_K_M.is_present(sdcpp_dir) && TURBO_Q4_K.is_present(sdcpp_dir) { TURBO_Q4_K } else { p.diffusion }
}

/// The Q4_K in the app's own folder once the Q4_K_M is there and no profile uses it any more,
/// so it can be deleted.
pub fn unused_old_dit(cfg: &crate::config::AppConfig) -> Option<PathBuf> {
    let old = TURBO_Q4_K.path(&cfg.sdcpp_dir);
    let used = cfg.profiles.iter().any(|p| p.diffusion_model == old);
    (TURBO_Q4_K_M.is_present(&cfg.sdcpp_dir) && !used && old.is_file()).then_some(old)
}

/// The VAE of new installs (0.9.3): Qwen's VAE with the decoder fine-tuned by madebyollin
/// (author of TAESD) to remove the 2-px checkerboard of the original (#21). Same tensors and
/// shapes, Qwen Research License like the model. Same-seed A/B on 5 cases at 1536² (2026-10-16):
/// checkerboard 10–48% → 1–4% (coherent 2-px amplitude, noise ≈ 2–3%), slightly more fine
/// detail, colours within 1/255, same speed.
pub const VAE: Download = Download {
    id: "vae",
    label: "Qwen-Image 2.1 VAE (texture fix)",
    kind: FileKind::Model,
    url: "https://huggingface.co/madebyollin/texture-fix-vae-for-qwen-image-2.1/resolve/main/texture_fix_vae_for_qwen_image_2.1_bf16.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/madebyollin/texture-fix-vae-for-qwen-image-2.1",
    size: 675_509_688,
    sha256: "36f56608b02077a50a08ea3dbcdb88351298ceba49948f41f9f87186378e6908",
    dest: "models/qwen21/texture_fix_vae_for_qwen_image_2.1_bf16.safetensors",
    provides: &[],
    engine_tag: None,
};

/// Qwen's original VAE, installed up to 0.9.2. Kept while its owner has not chosen the texture
/// fix ([`official_vae`]); deleted once they have ([`unused_original_vae`]).
pub const VAE_ORIGINAL: Download = Download {
    id: "vae_original",
    label: "Qwen-Image 2.1 VAE",
    kind: FileKind::Model,
    url: "https://huggingface.co/Comfy-Org/Qwen-Image-2.1/resolve/main/vae/qwen_image_2.1_vae_bf16.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/Comfy-Org/Qwen-Image-2.1/tree/main/vae",
    size: 675_509_688,
    sha256: "bb21f7473051e1ac368515dd3f2e15cd44d7a11748ee8823e1ddca3e4876b7c9",
    dest: "models/qwen21/qwen_image_2.1_vae_bf16.safetensors",
    provides: &[],
    engine_tag: None,
};

/// The VAE the official files use in `sdcpp_dir`: the texture fix once it is there, else the
/// original of an earlier install (its owner has not accepted the new one), else the texture
/// fix to download. Updating is the user's choice, so nothing here downloads it uninvited.
pub fn official_vae(sdcpp_dir: &Path) -> Download {
    if !VAE.is_present(sdcpp_dir) && VAE_ORIGINAL.is_present(sdcpp_dir) { VAE_ORIGINAL } else { VAE }
}

/// The original VAE in the app's own folder once the texture fix replaced it: no profile
/// uses it any more, so it can be deleted.
pub fn unused_original_vae(cfg: &crate::config::AppConfig) -> Option<PathBuf> {
    let old = VAE_ORIGINAL.path(&cfg.sdcpp_dir);
    let used = cfg.profiles.iter().any(|p| p.vae == old);
    (VAE.is_present(&cfg.sdcpp_dir) && !used && old.is_file()).then_some(old)
}

/// What the image-model update (0.11.1) offers for the active model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DitUpdate {
    /// The official files still use the Q4_K: switch to the Q4_K_M and delete the Q4_K.
    Official,
    /// The user's own image model is that same Q4_K (any name, any folder): a suggestion to use
    /// the Q4_K_M from the app's folder instead. Their file is never touched.
    Own,
}

/// [`DitUpdate`] for the active model; None when it already uses the Q4_K_M or the user chose
/// another file (their choice: no offer).
pub fn dit_update(cfg: &crate::config::AppConfig) -> Option<DitUpdate> {
    dit_update_with(cfg, crate::modelfile::is_old_turbo_q4k)
}

/// [`dit_update`], `is_old` telling whether a file of the user's is the Q4_K.
fn dit_update_with(cfg: &crate::config::AppConfig, is_old: impl Fn(&Path) -> bool) -> Option<DitUpdate> {
    let p = cfg.profile();
    if p.is_official() {
        (p.diffusion_model == TURBO_Q4_K.path(&cfg.sdcpp_dir)).then_some(DitUpdate::Official)
    } else {
        is_old(&p.diffusion_model).then_some(DitUpdate::Own)
    }
}

/// Text encoder from Qwen's own GGUF repository (the one sd.cpp's docs point to).
pub const TEXT_ENCODER_Q4_K_M: Download = Download {
    id: "text_encoder_q4_k_m",
    label: "Qwen3-VL 8B text encoder Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/Qwen/Qwen3-VL-8B-Instruct-GGUF/resolve/main/Qwen3VL-8B-Instruct-Q4_K_M.gguf",
    fallback_urls: &[],
    page: QWEN_TE,
    size: 5_027_784_800,
    sha256: "67d1659bfe71b89d50b45a4ad1a9e5b997e5bb16ce5da66a6a6167abd569e9e2",
    dest: "models/qwen21/Qwen3VL-8B-Instruct-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

pub const TEXT_ENCODER_Q8_0: Download = Download {
    id: "text_encoder_q8_0",
    label: "Qwen3-VL 8B text encoder Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/Qwen/Qwen3-VL-8B-Instruct-GGUF/resolve/main/Qwen3VL-8B-Instruct-Q8_0.gguf",
    fallback_urls: &[],
    page: QWEN_TE,
    size: 8_709_519_456,
    sha256: "0d264b3941185d00a74f75c4245521dae088ff1efc90ab8d1754e83f5844adb0",
    dest: "models/qwen21/Qwen3VL-8B-Instruct-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// Vision projector: lets the text encoder see reference images (needed for editing).
pub const VISION_PROJECTOR: Download = Download {
    id: "vision_projector",
    label: "Qwen3-VL vision projector",
    kind: FileKind::Model,
    url: "https://huggingface.co/Qwen/Qwen3-VL-8B-Instruct-GGUF/resolve/main/mmproj-Qwen3VL-8B-Instruct-F16.gguf",
    fallback_urls: &[],
    page: QWEN_TE,
    size: 1_159_029_824,
    sha256: "ca524100ebf825c9a870db1c580d03879e0da0ab2541697e2458e64891cf9d38",
    dest: "models/qwen21/mmproj-Qwen3VL-8B-Instruct-F16.gguf",
    provides: &[],
    engine_tag: None,
};

// ---------------------------------------------------------------------------------------
// Krea 2 Turbo (fork): the files sd.cpp's docs/krea2.md points to, pinned from the Hugging
// Face API on 2026-10-27. Krea 2 needs stable-diffusion.cpp master-721 or later; Kokon's engine
// (kokon-1013, upstream master-1013) has it.
// ---------------------------------------------------------------------------------------

/// Folder under the stable-diffusion.cpp folder that holds the Krea 2 weights.
pub const KREA2_SUBDIR: &str = "models/krea2";
const KREA2_GGUFS: &str = "https://huggingface.co/realrebelai/KREA-2_GGUFs/tree/main/TURBO";
const KREA2_TE: &str = "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/tree/main";

/// Krea 2 Turbo, 4-bit (realrebelai's GGUF of krea/Krea-2-Turbo, Krea 2 Community License; the
/// file Unsloth Studio runs end to end on sd.cpp). 12.9B parameters: ~3 GB more than Qwen's Q4_K_M.
pub const KREA2_TURBO_Q4_K_M: Download = Download {
    id: "krea2_turbo_q4_k_m",
    label: "Krea 2 Turbo Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/realrebelai/KREA-2_GGUFs/resolve/main/TURBO/Krea-2-Turbo-Q4_K_M.gguf",
    fallback_urls: &[],
    page: KREA2_GGUFS,
    size: 7_216_993_376,
    sha256: "273a98be1afe317bc7228403b6434647eaf866cebe6aff1980c401b950473807",
    dest: "models/krea2/Krea-2-Turbo-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

/// Krea 2 Turbo, 8-bit: for 24 GB cards and up.
pub const KREA2_TURBO_Q8_0: Download = Download {
    id: "krea2_turbo_q8_0",
    label: "Krea 2 Turbo Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/realrebelai/KREA-2_GGUFs/resolve/main/TURBO/Krea-2-Turbo-Q8_0.gguf",
    fallback_urls: &[],
    page: KREA2_GGUFS,
    size: 13_625_717_856,
    sha256: "b98b339068e1e26a9bd01f987d9dcae3f4a4913b8c0d571f5ddb068194e8e500",
    dest: "models/krea2/Krea-2-Turbo-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// Krea 2's text encoder, Qwen3-VL 4B, from Qwen's own GGUF repository (sd.cpp's docs).
pub const KREA2_TEXT_ENCODER_Q8_0: Download = Download {
    id: "krea2_text_encoder_q8_0",
    label: "Qwen3-VL 4B text encoder Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/main/Qwen3VL-4B-Instruct-Q8_0.gguf",
    fallback_urls: &[],
    page: KREA2_TE,
    size: 4_280_406_144,
    sha256: "054721f478bc5fa6beffb7f38eae575d45298f88cbb8d2f83ef675a727863eb1",
    dest: "models/krea2/Qwen3VL-4B-Instruct-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// The 4-bit text encoder, for the 8 GB preset (system RAM is often short there too).
pub const KREA2_TEXT_ENCODER_Q4_K_M: Download = Download {
    id: "krea2_text_encoder_q4_k_m",
    label: "Qwen3-VL 4B text encoder Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/main/Qwen3VL-4B-Instruct-Q4_K_M.gguf",
    fallback_urls: &[],
    page: KREA2_TE,
    size: 2_497_281_664,
    sha256: "66358cb18bb6b3b1b6675aa412c7a88ef01d228f481184d13668e5201c730a0a",
    dest: "models/krea2/Qwen3VL-4B-Instruct-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

/// Krea 2's VAE: the Wan 2.1 VAE named in sd.cpp's docs/krea2.md (not Qwen-Image 2.1's VAE).
pub const KREA2_VAE: Download = Download {
    id: "krea2_vae",
    label: "Wan 2.1 VAE (Krea 2)",
    kind: FileKind::Model,
    url: "https://huggingface.co/Comfy-Org/Wan_2.1_ComfyUI_repackaged/resolve/main/split_files/vae/wan_2.1_vae.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/Comfy-Org/Wan_2.1_ComfyUI_repackaged/tree/main/split_files/vae",
    size: 253_815_318,
    sha256: "2fc39d31359a4b0a64f55876d8ff7fa8d780956ae2cb13463b0223e15148976b",
    dest: "models/krea2/wan_2.1_vae.safetensors",
    provides: &[],
    engine_tag: None,
};

/// Krea 2 Turbo's image model and text encoder for a hardware preset. Not measured on real
/// hardware yet: derived from the file sizes (Q4_K_M 7.2 GB, Q8_0 13.6 GB) with the text encoder
/// in system RAM as for Qwen; below 24 GB the 4-bit file, which sd.cpp partly offloads on 8 GB.
pub fn krea2_files(p: &Preset) -> (Download, Download) {
    let dit = if p.min_vram_mib >= 20 * 1024 { KREA2_TURBO_Q8_0 } else { KREA2_TURBO_Q4_K_M };
    let te = if p.id == "8gb" { KREA2_TEXT_ENCODER_Q4_K_M } else { KREA2_TEXT_ENCODER_Q8_0 };
    (dit, te)
}

// ---------------------------------------------------------------------------------------
// MOSS-Image SFT (fork): the files sd.cpp's docs/moss_image.md points to, pinned from the
// Hugging Face API on 2026-10-27. Apache-2.0 (model and GGUF); Qwen3.5 under its own license.
// ---------------------------------------------------------------------------------------

/// Folder under the stable-diffusion.cpp folder that holds the MOSS-Image weights.
pub const MOSS_SUBDIR: &str = "models/moss-image";
const MOSS_GGUFS: &str = "https://huggingface.co/leejet/MOSS-Image-SFT-GGUF/tree/main";
const MOSS_TE: &str = "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/tree/main";

/// MOSS-Image SFT, 4-bit (leejet's GGUF, made with stable-diffusion.cpp). 5B parameters.
pub const MOSS_SFT_Q4_K: Download = Download {
    id: "moss_sft_q4_k",
    label: "MOSS-Image SFT Q4_K",
    kind: FileKind::Model,
    url: "https://huggingface.co/leejet/MOSS-Image-SFT-GGUF/resolve/main/MOSS-Image-SFT-Q4_K.gguf",
    fallback_urls: &[],
    page: MOSS_GGUFS,
    size: 3_327_400_800,
    sha256: "902dbb0364d8b313cd91792b3cfe7c87b987386f0c5414986f3f1027b82b2225",
    dest: "models/moss-image/MOSS-Image-SFT-Q4_K.gguf",
    provides: &[],
    engine_tag: None,
};

/// MOSS-Image SFT, 8-bit: for 16 GB cards and up (5.7 GB, smaller than Krea 2's 4-bit file).
pub const MOSS_SFT_Q8_0: Download = Download {
    id: "moss_sft_q8_0",
    label: "MOSS-Image SFT Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/leejet/MOSS-Image-SFT-GGUF/resolve/main/MOSS-Image-SFT-Q8_0.gguf",
    fallback_urls: &[],
    page: MOSS_GGUFS,
    size: 5_705_571_168,
    sha256: "740040af6492ae5f951d5b7a8cb56927c1a02e64696f4bd4bd124bb798ce5635",
    dest: "models/moss-image/MOSS-Image-SFT-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// MOSS-Image's text encoder, Qwen3.5 9B, 4-bit (Unsloth's GGUF, as in sd.cpp's docs).
pub const MOSS_TEXT_ENCODER_Q4_K_M: Download = Download {
    id: "moss_text_encoder_q4_k_m",
    label: "Qwen3.5 9B text encoder Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf",
    fallback_urls: &[],
    page: MOSS_TE,
    size: 5_680_522_464,
    sha256: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
    dest: "models/moss-image/Qwen3.5-9B-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

/// The 8-bit text encoder, for the 32 GB+ preset (as the Qwen files there).
pub const MOSS_TEXT_ENCODER_Q8_0: Download = Download {
    id: "moss_text_encoder_q8_0",
    label: "Qwen3.5 9B text encoder Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q8_0.gguf",
    fallback_urls: &[],
    page: MOSS_TE,
    size: 9_527_502_048,
    sha256: "809626574d0cb43d4becfa56169980da2bb448f2299270f7be443cb89d0a6ae4",
    dest: "models/moss-image/Qwen3.5-9B-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// MOSS-Image's VAE: the FLUX.2 VAE (Comfy-Org's MOSS-Image package).
pub const MOSS_VAE: Download = Download {
    id: "moss_vae",
    label: "FLUX.2 VAE (MOSS-Image)",
    kind: FileKind::Model,
    url: "https://huggingface.co/Comfy-Org/MOSS-Image/resolve/main/vae/flux2-vae.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/Comfy-Org/MOSS-Image/tree/main/vae",
    size: 336_211_292,
    sha256: "868fe7b343cc8f3a19dbcfcafbc3d5f888802be3f89bd81b65b3621a066ce8f3",
    dest: "models/moss-image/flux2-vae.safetensors",
    provides: &[],
    engine_tag: None,
};

/// Qwen3.5's tokenizer, passed with `--tokenizer`: its vocabulary differs from the Qwen
/// tokenizer the engine embeds (sd.cpp's docs/moss_image.md).
pub const MOSS_TOKENIZER: Download = Download {
    id: "moss_tokenizer",
    label: "Qwen3.5 tokenizer (MOSS-Image)",
    kind: FileKind::Model,
    url: "https://huggingface.co/OpenMOSS-Team/MOSS-Image-SFT/resolve/main/tokenizer/tokenizer.json",
    fallback_urls: &["https://huggingface.co/OpenMOSS-Team/MOSS-Image-Base/resolve/main/tokenizer/tokenizer.json"],
    page: "https://huggingface.co/OpenMOSS-Team/MOSS-Image-SFT/tree/main/tokenizer",
    size: 19_989_325,
    sha256: "06b9509352d2af50381ab2247e083b80d32d5c0aba91c272ca9ff729b6a0e523",
    dest: "models/moss-image/tokenizer.json",
    provides: &[],
    engine_tag: None,
};

/// MOSS-Image SFT's image model and text encoder for a hardware preset. Not measured on real
/// hardware yet: derived from the file sizes with the text encoder in system RAM as for Qwen.
pub fn moss_files(p: &Preset) -> (Download, Download) {
    let dit = if p.min_vram_mib >= 14 * 1024 { MOSS_SFT_Q8_0 } else { MOSS_SFT_Q4_K };
    let te = if p.min_vram_mib >= 28 * 1024 { MOSS_TEXT_ENCODER_Q8_0 } else { MOSS_TEXT_ENCODER_Q4_K_M };
    (dit, te)
}

/// Every MOSS-Image file the catalog knows (found by file name in [`profile_model_downloads`]).
pub const MOSS_DOWNLOADS: &[Download] = &[MOSS_SFT_Q4_K, MOSS_SFT_Q8_0, MOSS_TEXT_ENCODER_Q4_K_M, MOSS_TEXT_ENCODER_Q8_0, MOSS_VAE, MOSS_TOKENIZER];

// ---------------------------------------------------------------------------------------
// Fork: Juggernaut Moss Turbo (KandooAI), pinned from the Hugging Face API on 2026-11-24. Apache-2.0.
// KandooAI's GGUFs keep Diffusers' separate q, k and v, which sd.cpp joins into MOSS-Image's qkv as
// it loads them (`convert_moss_image_dit_name`); text encoder, tokenizer and VAE are MOSS-Image's.
// ---------------------------------------------------------------------------------------

pub const JUGGERNAUT_PAGE: &str = "https://huggingface.co/Kandoo/Juggernaut-Moss-Turbo-Beta";
/// KandooAI's prompting guide (24 pages; the source of its built-in Prompt+ instructions).
pub const JUGGERNAUT_GUIDE: &str = "https://huggingface.co/Kandoo/Juggernaut-Moss-Turbo-Beta/blob/main/Juggernaut_Moss_Prompting_Guide.pdf";

/// Juggernaut Moss Turbo, 4-bit: for cards under 14 GB (its card: "changes the image more").
pub const JUGGERNAUT_Q4_0: Download = Download {
    id: "juggernaut_moss_turbo_q4_0",
    label: "Juggernaut Moss Turbo Q4_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/Kandoo/Juggernaut-Moss-Turbo-Beta/resolve/bc82aa92688fee30389fd5b0d29f9e20dcccd14d/juggernaut_moss_turbo_v1-Q4_0.gguf",
    fallback_urls: &[],
    page: JUGGERNAUT_PAGE,
    size: 3_328_176_320,
    sha256: "debbbbe1569c1419a6e96488dc057f57b09b27df3f68c0b5bc5b51c952be07ef",
    dest: "models/juggernaut-moss/juggernaut_moss_turbo_v1-Q4_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// Juggernaut Moss Turbo, 8-bit: "practically the same as BF16" (its model card).
pub const JUGGERNAUT_Q8_0: Download = Download {
    id: "juggernaut_moss_turbo_q8_0",
    label: "Juggernaut Moss Turbo Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/Kandoo/Juggernaut-Moss-Turbo-Beta/resolve/bc82aa92688fee30389fd5b0d29f9e20dcccd14d/juggernaut_moss_turbo_v1-Q8_0.gguf",
    fallback_urls: &[],
    page: JUGGERNAUT_PAGE,
    size: 5_706_346_688,
    sha256: "7e01c141762c9c7ce4eca95ce3adc74e28b402da21fe02f2c0508372eb60745b",
    dest: "models/juggernaut-moss/juggernaut_moss_turbo_v1-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// Juggernaut Moss Turbo's image model for a hardware preset: 8-bit from 14 GB, as MOSS-Image's.
pub fn juggernaut_files(p: &Preset) -> Download {
    if p.min_vram_mib >= 14 * 1024 { JUGGERNAUT_Q8_0 } else { JUGGERNAUT_Q4_0 }
}

/// The Juggernaut Moss files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const JUGGERNAUT_DOWNLOADS: &[Download] = &[JUGGERNAUT_Q4_0, JUGGERNAUT_Q8_0];

// ---------------------------------------------------------------------------------------
// Fork: Moss-Frame 1.0 (JCMODEL), pinned from the Hugging Face API on 2026-12-05: a 4-step fine-tune of
// MOSS-Image SFT, shipped only as a ComfyUI INT8 file. Its author allows free use (Reddit, 2026-12-05).
// The INT8 file is downloaded, turned into a Q8_0 GGUF on the user's machine (int8_gguf.rs) and then
// deleted; text encoder, tokenizer and VAE are MOSS-Image's.
// ---------------------------------------------------------------------------------------

pub const MOSS_FRAME_PAGE: &str = "https://huggingface.co/JCMODEL/Moss-Frame";

/// Moss-Frame 1.0. `size` and `sha256` are the INT8 download's; `dest` is the GGUF made from it
/// ([`Download::converted_from`]).
pub const MOSS_FRAME: Download = Download {
    id: "moss_frame_v1",
    label: "Moss-Frame 1.0 (converted to Q8_0 after the download)",
    kind: FileKind::Model,
    url: "https://huggingface.co/JCMODEL/Moss-Frame/resolve/405304c71b10c31780dd1a35840d37f939a8982a/moss-frame-v1.0-int8-4step.safetensors",
    fallback_urls: &[],
    page: MOSS_FRAME_PAGE,
    size: 5_413_693_208,
    sha256: "2edc6024f8f5ef37b872516b75785090a6fdbd59298a1f9bceb848d9566646bd",
    dest: "models/moss-frame/moss-frame-v1.0-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// The Moss-Frame files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const MOSS_FRAME_DOWNLOADS: &[Download] = &[MOSS_FRAME];

// ---------------------------------------------------------------------------------------
// Fork: Layer+ (layers_plus.rs): Ming-Image-0.2-Design-Layer (inclusionAI, MIT), pinned from the
// Hugging Face API on 2026-12-09. The text encoder is our Q4_K_M GGUF of Comfy-Org's BF16 file
// (sd-cli -M convert, recipe on its model card); on an RTX 3090 its layers differ from BF16's by
// under 0.6 of 255. Diffusion model and VAE are Comfy-Org's, the tokenizer inclusionAI's.
// ---------------------------------------------------------------------------------------

pub const MING_LAYER_PAGE: &str = "https://huggingface.co/sebmue/Ming-Image-0.2-Design-Layer-GGUF";

pub const MING_LAYER_DIT: Download = Download {
    id: "ming_layer_dit",
    label: "Layer+ image model (Ming-Image-0.2-Design-Layer, INT8)",
    kind: FileKind::Model,
    url: "https://huggingface.co/Comfy-Org/Ming-Image/resolve/6d403d8d73dcad7de33d60c856ceeb1e6a90e591/diffusion_models/ming_image_0.2_design_layer_int8_convrot.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/Comfy-Org/Ming-Image",
    size: 6_175_255_481,
    sha256: "b5fab38660e0350634a199a04f39b019ec5fe0d134b60934a3541bf28dd5b86f",
    dest: "models/ming-layer/ming_image_0.2_design_layer_int8_convrot.safetensors",
    provides: &[],
    engine_tag: None,
};

pub const MING_LAYER_TEXT_ENCODER: Download = Download {
    id: "ming_layer_te",
    label: "Layer+ text encoder (Ling-mini 2.0 layer, Q4_K_M)",
    kind: FileKind::Model,
    url: "https://huggingface.co/sebmue/Ming-Image-0.2-Design-Layer-GGUF/resolve/21d16b8daec927d8e11f380e9f457814e186afd1/ming_image_0.2_ling_mini_2.0_layer_Q4_K_M.gguf",
    fallback_urls: &[],
    page: MING_LAYER_PAGE,
    size: 12_300_020_544,
    sha256: "c7019318f5e8679434a37c4cebcc6edd621a127633923b0df8ff7ac6f8c84871",
    dest: "models/ming-layer/ming_image_0.2_ling_mini_2.0_layer_Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

pub const MING_LAYER_VAE: Download = Download {
    id: "ming_layer_vae",
    label: "Layer+ VAE (Ming-Image)",
    kind: FileKind::Model,
    url: "https://huggingface.co/Comfy-Org/Ming-Image/resolve/6d403d8d73dcad7de33d60c856ceeb1e6a90e591/vae/ming_image_vae_bf16.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/Comfy-Org/Ming-Image",
    size: 253_816_696,
    sha256: "7f5bed402dc8c77dc2e0ab1929a85d4df433b7cf7b599dfa8c353da98db0b90a",
    dest: "models/ming-layer/ming_image_vae_bf16.safetensors",
    provides: &[],
    engine_tag: None,
};

pub const MING_LAYER_TOKENIZER: Download = Download {
    id: "ming_layer_tokenizer",
    label: "Layer+ tokenizer (Ming-Image-0.2-Design-Layer)",
    kind: FileKind::Model,
    url: "https://huggingface.co/inclusionAI/Ming-Image-0.2-Design-Layer/resolve/8cee63bf56703672f8a3a3b0a92fb34b9424d1ec/mllm/tokenizer.json",
    fallback_urls: &[],
    page: "https://huggingface.co/inclusionAI/Ming-Image-0.2-Design-Layer",
    size: 12_210_708,
    sha256: "e4f5fe09e7484071da5fa93cfb82f7db15c0ebf9b6ee9821599c5a997563ee96",
    dest: "models/ming-layer/tokenizer.json",
    provides: &[],
    engine_tag: None,
};

/// Everything Layer+ needs, fetched from the Layers lab (not part of any model).
pub const MING_LAYER_DOWNLOADS: &[Download] = &[MING_LAYER_TEXT_ENCODER, MING_LAYER_DIT, MING_LAYER_VAE, MING_LAYER_TOKENIZER];

/// Downloads that are converted into their `dest` after the download (the INT8 file is deleted then).
const CONVERTED: &[&str] = &[MOSS_FRAME.id];

// ---------------------------------------------------------------------------------------
// Fork: SenseNova U1.6 8B MoT (SenseNova), pinned from the Hugging Face API on 2026-11-29. Apache-2.0.
// SenseNova's own GGUFs (the understanding and generation weights in one file, diffusers names); the
// engine finds the model by `language_model.model.layers.0.self_attn.q_proj_mot_gen.weight` and
// embeds its tokenizer. ComfyUI's int8 file is not used: its weights are Hadamard-rotated per 256
// columns ("convrot"), which only ComfyUI's kernels undo.
// ---------------------------------------------------------------------------------------

pub const SENSENOVA_PAGE: &str = "https://huggingface.co/sensenova/SenseNova-U1.6-8B-MoT-GGUF";

/// SenseNova U1.6, 8-bit: for 24 GB and more. RTX 3090 (2026-11-29): 19.0 GB of weights and 0.56 GB
/// of compute at 2048² on the card.
pub const SENSENOVA_Q8_0: Download = Download {
    id: "sensenova_u16_q8_0",
    label: "SenseNova U1.6 Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/sensenova/SenseNova-U1.6-8B-MoT-GGUF/resolve/2427072366e0ea0688caac703727e02022641ac3/SenseNova-U1.6-8B-MoT-Q8_0.gguf",
    fallback_urls: &[],
    page: SENSENOVA_PAGE,
    size: 20_695_981_472,
    sha256: "097ca40a942211c89fe0e945add3d159839e904a16feb5f9d0d14ba8e6644806",
    dest: "models/sensenova/SenseNova-U1.6-8B-MoT-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// SenseNova U1.6, 6-bit: for 16 GB cards (15.3 GB of weights on an RTX 3090; auto-fit keeps what
/// doesn't fit in RAM).
pub const SENSENOVA_Q6_K: Download = Download {
    id: "sensenova_u16_q6_k",
    label: "SenseNova U1.6 Q6_K",
    kind: FileKind::Model,
    url: "https://huggingface.co/sensenova/SenseNova-U1.6-8B-MoT-GGUF/resolve/2427072366e0ea0688caac703727e02022641ac3/SenseNova-U1.6-8B-MoT-Q6_K.gguf",
    fallback_urls: &[],
    page: SENSENOVA_PAGE,
    size: 16_620_178_848,
    sha256: "e538414f42201294471a5fb8ec58e54af57e260cac297daa529829be294d1b9b",
    dest: "models/sensenova/SenseNova-U1.6-8B-MoT-Q6_K.gguf",
    provides: &[],
    engine_tag: None,
};

/// SenseNova U1.6, 4-bit: for cards under 16 GB.
pub const SENSENOVA_Q4_0: Download = Download {
    id: "sensenova_u16_q4_0",
    label: "SenseNova U1.6 Q4_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/sensenova/SenseNova-U1.6-8B-MoT-GGUF/resolve/2427072366e0ea0688caac703727e02022641ac3/SenseNova-U1.6-8B-MoT-Q4_0.gguf",
    fallback_urls: &[],
    page: SENSENOVA_PAGE,
    size: 12_281_421_216,
    sha256: "135ccdde87ebf92f76a6f7a17d604f91df6ba15718f1dd847e0dbb766e8ad28b",
    dest: "models/sensenova/SenseNova-U1.6-8B-MoT-Q4_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// SenseNova's image model for a hardware preset: Q8_0 from 24 GB, Q6_K for 16 GB, else Q4_0.
///
/// No 8-step LoRA: SenseNova's (sensenova/SenseNova-U1.6-8B-MoT-LoRAs) changes each weight by about
/// 6e-6, 200x less than a Q8_0 step (1.1e-3), so merging it into a quantized file rounds it away
/// (measured on layer 10's down projection: 0.13 correlation with the LoRA); and the engine (commit
/// 1814814) does not apply runtime LoRAs to this model (it keeps only `model.diffusion_model.*`
/// names, while SenseNova loads with bare names). RTX 3090, 2026-11-29: the merged file gave hazy
/// images at 8 steps; 50 steps at CFG 4 match SenseNova's showcases.
pub fn sensenova_files(p: &Preset) -> Download {
    if p.min_vram_mib >= 20 * 1024 {
        SENSENOVA_Q8_0
    } else if p.min_vram_mib >= 14 * 1024 {
        SENSENOVA_Q6_K
    } else {
        SENSENOVA_Q4_0
    }
}

/// The SenseNova files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const SENSENOVA_DOWNLOADS: &[Download] = &[SENSENOVA_Q4_0, SENSENOVA_Q6_K, SENSENOVA_Q8_0];

// Fork: MiniMax H3 Image (MiniMaxAI/MiniMax-H3-Image, MiniMax's own licence: not for use in the EU, the UK,
// South Korea or the USA, see `config::MINIMAX_H3`): Unsloth's GGUF of the pruned model (with its 6-step
// heads), the MiniMax-H3 Qwen3-VL 32B text encoder (leejet's GGUF, shared with MiniMax H3) and ComfyUI's
// image VAE. Pinned from the Hugging Face API on 2026-11-30. Not run by Kokon's team (licence).
pub const MINIMAX_H3_PAGE: &str = "https://huggingface.co/MiniMaxAI/MiniMax-H3-Image";
/// Its licence, linked before the download.
pub const MINIMAX_H3_LICENSE: &str = "https://huggingface.co/MiniMaxAI/MiniMax-H3-Image/blob/main/LICENSE";
const MINIMAX_H3_GGUFS: &str = "https://huggingface.co/unsloth/MiniMax-H3-Image-GGUF";

pub const MINIMAX_H3_UD_Q2_K_XL: Download = Download {
    id: "minimax_h3_ud_q2_k_xl",
    label: "MiniMax H3 Image UD-Q2_K_XL",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/MiniMax-H3-Image-GGUF/resolve/0d25c7349e007529691bbc0f4426b579fce7de01/minimax_h3_image_pruned-UD-Q2_K_XL.gguf",
    fallback_urls: &[],
    page: MINIMAX_H3_GGUFS,
    size: 8_676_733_664,
    sha256: "7eb16a32413d3bacb0e795f245ae68a8c3efff35debb7e74b4c13ba744eb8f5d",
    dest: "models/minimax-h3-image/minimax_h3_image_pruned-UD-Q2_K_XL.gguf",
    provides: &[],
    engine_tag: None,
};

pub const MINIMAX_H3_UD_Q3_K_XL: Download = Download {
    id: "minimax_h3_ud_q3_k_xl",
    label: "MiniMax H3 Image UD-Q3_K_XL",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/MiniMax-H3-Image-GGUF/resolve/0d25c7349e007529691bbc0f4426b579fce7de01/minimax_h3_image_pruned-UD-Q3_K_XL.gguf",
    fallback_urls: &[],
    page: MINIMAX_H3_GGUFS,
    size: 11_359_142_624,
    sha256: "e923fb3d847b62d856f2d6bf12c98e46860f6721516b641889c4b841849defe0",
    dest: "models/minimax-h3-image/minimax_h3_image_pruned-UD-Q3_K_XL.gguf",
    provides: &[],
    engine_tag: None,
};

pub const MINIMAX_H3_UD_Q4_K_XL: Download = Download {
    id: "minimax_h3_ud_q4_k_xl",
    label: "MiniMax H3 Image UD-Q4_K_XL",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/MiniMax-H3-Image-GGUF/resolve/0d25c7349e007529691bbc0f4426b579fce7de01/minimax_h3_image_pruned-UD-Q4_K_XL.gguf",
    fallback_urls: &[],
    page: MINIMAX_H3_GGUFS,
    size: 13_607_428_832,
    sha256: "90616d8cef7d4c234485c17ba63db85db1cbe38f50400e66e704060c2494ffdd",
    dest: "models/minimax-h3-image/minimax_h3_image_pruned-UD-Q4_K_XL.gguf",
    provides: &[],
    engine_tag: None,
};

pub const MINIMAX_H3_Q8_0: Download = Download {
    id: "minimax_h3_q8_0",
    label: "MiniMax H3 Image Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/MiniMax-H3-Image-GGUF/resolve/0d25c7349e007529691bbc0f4426b579fce7de01/minimax_h3_image_pruned-Q8_0.gguf",
    fallback_urls: &[],
    page: MINIMAX_H3_GGUFS,
    size: 22_026_760_928,
    sha256: "ff5ed88d968e9fc3c3352101592ba83f963879ae3118ce9ab9eb7946aad70255",
    dest: "models/minimax-h3-image/minimax_h3_image_pruned-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// MiniMax H3's text encoder: its own Qwen3-VL 32B (not the stock model), 4-bit.
pub const MINIMAX_H3_TEXT_ENCODER: Download = Download {
    id: "minimax_h3_text_encoder_q4_k_m",
    label: "MiniMax H3 text encoder (Qwen3-VL 32B) Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/leejet/MiniMax-H3-GGUF/resolve/eee1dd2f05b755b28bd1b785925cbfeebfcba9d9/qwen3vl_32b_minimax_h3-Q4_K_M.gguf",
    fallback_urls: &[],
    page: "https://huggingface.co/leejet/MiniMax-H3-GGUF",
    size: 18_218_065_024,
    sha256: "11e6efe70a57ce7f4838c47bdbd1a1c4b8ce10e2b7747f1b065990b70f4b05fc",
    dest: "models/minimax-h3-image/qwen3vl_32b_minimax_h3-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

pub const MINIMAX_H3_VAE: Download = Download {
    id: "minimax_h3_image_vae",
    label: "MiniMax H3 Image VAE",
    kind: FileKind::Model,
    url: "https://huggingface.co/Comfy-Org/MiniMax-H3-Image/resolve/a70325ac34ca5c0c83df578bb5e02237460c1d8d/vae/minimax_h3_image_vae_fp16.safetensors",
    fallback_urls: &[],
    page: "https://huggingface.co/Comfy-Org/MiniMax-H3-Image",
    size: 1_168_505_312,
    sha256: "d80e9c2e5cfc9844869961ff5a58c9a9e52182df6bfb30b26018dd7f348721af",
    dest: "models/minimax-h3-image/minimax_h3_image_vae_fp16.safetensors",
    provides: &[],
    engine_tag: None,
};

/// MiniMax H3 Image's model for a hardware preset. Unsloth (its model card, 2026-11): on a 24 GB card
/// UD-Q4_K_XL is the faster choice, Q8_0 does not fit next to the compute buffers; so Q8_0 from 32 GB,
/// UD-Q4_K_XL from 20 GB, UD-Q3_K_XL from 14 GB, UD-Q2_K_XL below.
pub fn minimax_h3_files(p: &Preset) -> Download {
    match p.min_vram_mib {
        m if m >= 32 * 1024 => MINIMAX_H3_Q8_0,
        m if m >= 20 * 1024 => MINIMAX_H3_UD_Q4_K_XL,
        m if m >= 14 * 1024 => MINIMAX_H3_UD_Q3_K_XL,
        _ => MINIMAX_H3_UD_Q2_K_XL,
    }
}

/// The MiniMax H3 Image files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const MINIMAX_H3_DOWNLOADS: &[Download] = &[MINIMAX_H3_UD_Q2_K_XL, MINIMAX_H3_UD_Q3_K_XL, MINIMAX_H3_UD_Q4_K_XL, MINIMAX_H3_Q8_0, MINIMAX_H3_TEXT_ENCODER, MINIMAX_H3_VAE];

// Fork: Ideogram 4.6 dev (`config::IDEOGRAM46`): leejet's GGUF made with stable-diffusion.cpp (ungated),
// pinned from the Hugging Face API on 2026-12-10. Ideogram 4.6 Non-Commercial licence. Its text encoder is
// the preset's Qwen3-VL 8B file and its VAE the FLUX.2 file (shared with Qwen-Image 2.1 and FLUX.3).
pub const IDEOGRAM46_PAGE: &str = "https://huggingface.co/ideogram-ai/Ideogram-4.6-dev";
/// Its licence, linked before the download.
pub const IDEOGRAM46_LICENSE: &str = "https://huggingface.co/ideogram-ai/Ideogram-4.6-dev/blob/main/model_licenses/LICENSE-IDEOGRAM-4-6-NON-COMMERCIAL";

/// Ideogram 4.6 dev, 4-bit. Q8_0 (10.1 GB) gave no visible gain on an edit and a poster (RTX 3090,
/// 2026-12-10), so the smaller file serves every card.
pub const IDEOGRAM46_Q4_K_M: Download = Download {
    id: "ideogram46_q4_k_m",
    label: "Ideogram 4.6 dev Q4_K_M",
    kind: FileKind::Model,
    url: "https://huggingface.co/leejet/Ideogram-4.6-dev-GGUF/resolve/b04f25e3dbe125cfbcd83d4eeea372eef9ebd70b/ideogram_4.6-Q4_K_M.gguf",
    fallback_urls: &[],
    page: "https://huggingface.co/leejet/Ideogram-4.6-dev-GGUF",
    size: 5_808_999_520,
    sha256: "9eab2ae11245f83db74bae76af1a6fae24d68f5de6fdcfb90ff8bd84a4323f0e",
    dest: "models/ideogram-4.6/ideogram_4.6-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

/// The Ideogram-only files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const IDEOGRAM46_DOWNLOADS: &[Download] = &[IDEOGRAM46_Q4_K_M];

// ---------------------------------------------------------------------------------------
// FLUX.3 Image Klein (fork): sd.cpp's docs/flux3.md, pinned from the Hugging Face API on
// 2026-10-28. FLUX Kommunity License (non-commercial; commercial outputs for qualifying users).
// Its text encoder is Krea 2's Qwen3-VL 4B file and its VAE MOSS-Image's FLUX.2 file (the same
// files, downloaded once whichever model comes first).
// ---------------------------------------------------------------------------------------

/// Folder under the stable-diffusion.cpp folder that holds the FLUX.3 weights.
pub const FLUX3_SUBDIR: &str = "models/flux3";
const FLUX3_GGUFS: &str = "https://huggingface.co/leejet/flux-3-image-klein-GGUF/tree/main";

/// FLUX.3 Image Klein, 4-bit (leejet's GGUF, made with stable-diffusion.cpp). 5.6B parameters.
pub const FLUX3_KLEIN_Q4_K: Download = Download {
    id: "flux3_klein_q4_k",
    label: "FLUX.3 Image Klein Q4_K",
    kind: FileKind::Model,
    url: "https://huggingface.co/leejet/flux-3-image-klein-GGUF/resolve/main/flux3-image-klein-Q4_K.gguf",
    fallback_urls: &[],
    page: FLUX3_GGUFS,
    size: 3_514_023_104,
    sha256: "19ddbfbed61da4bb16ebf169aaf48e9e5db43aba557be1ee537e9f00f586092e",
    dest: "models/flux3/flux3-image-klein-Q4_K.gguf",
    provides: &[],
    engine_tag: None,
};

/// FLUX.3 Image Klein, 8-bit: for 16 GB cards and up.
pub const FLUX3_KLEIN_Q8_0: Download = Download {
    id: "flux3_klein_q8_0",
    label: "FLUX.3 Image Klein Q8_0",
    kind: FileKind::Model,
    url: "https://huggingface.co/leejet/flux-3-image-klein-GGUF/resolve/main/flux3-image-klein-Q8_0.gguf",
    fallback_urls: &[],
    page: FLUX3_GGUFS,
    size: 6_151_716_032,
    sha256: "8b71ffd749bcacbd50cc0acca4f2d31a044c94412743e1e780db99bf13f89752",
    dest: "models/flux3/flux3-image-klein-Q8_0.gguf",
    provides: &[],
    engine_tag: None,
};

/// Qwen3-VL 4B's vision projector (Qwen's GGUF): lets Prompt+ look at FLUX.3's reference images.
/// The image model itself takes the references as latents, without it.
pub const QWEN3VL_4B_VISION: Download = Download {
    id: "qwen3vl_4b_vision",
    label: "Qwen3-VL 4B vision projector",
    kind: FileKind::Model,
    url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/main/mmproj-Qwen3VL-4B-Instruct-F16.gguf",
    fallback_urls: &[],
    page: KREA2_TE,
    size: 836_180_256,
    sha256: "256f3a43bd4205ffef48d6b92715e1e70b5b0e9aef06522584967513a9985331",
    dest: "models/flux3/mmproj-Qwen3VL-4B-Instruct-F16.gguf",
    provides: &[],
    engine_tag: None,
};

/// FLUX.3 Image Klein's image model and (shared) text encoder for a hardware preset. Not measured
/// on real hardware yet: derived from the file sizes with the text encoder in system RAM.
pub fn flux3_files(p: &Preset) -> (Download, Download) {
    let dit = if p.min_vram_mib >= 14 * 1024 { FLUX3_KLEIN_Q8_0 } else { FLUX3_KLEIN_Q4_K };
    (dit, krea2_files(p).1)
}

/// The FLUX.3-only files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const FLUX3_DOWNLOADS: &[Download] = &[FLUX3_KLEIN_Q4_K, FLUX3_KLEIN_Q8_0, QWEN3VL_4B_VISION];

// ---------------------------------------------------------------------------------------
// Fibo 2.0 (fork): sd.cpp's docs/fibo2.md, realrebelai's GGUFs (the source of the Krea 2 GGUFs),
// pinned from the Hugging Face API on 2026-10-28. CC BY-NC 4.0 (non-commercial). Text encoder,
// vision projector and VAE are FLUX.3 Image Klein's files.
// ---------------------------------------------------------------------------------------

/// Folder under the stable-diffusion.cpp folder that holds the Fibo 2.0 weights.
pub const FIBO2_SUBDIR: &str = "models/fibo2";
const FIBO2_GGUFS: &str = "https://huggingface.co/realrebelai/Fibo-2.0_GGUFs/tree/main";

macro_rules! fibo2_gguf {
    ($name:ident, $id:literal, $label:literal, $file:literal, $size:literal, $sha:literal) => {
        pub const $name: Download = Download {
            id: $id,
            label: $label,
            kind: FileKind::Model,
            url: concat!("https://huggingface.co/realrebelai/Fibo-2.0_GGUFs/resolve/main/", $file),
            fallback_urls: &[],
            page: FIBO2_GGUFS,
            size: $size,
            sha256: $sha,
            dest: concat!("models/fibo2/", $file),
            provides: &[],
            engine_tag: None,
        };
    };
}

fibo2_gguf!(FIBO2_DEV_Q4_0, "fibo2_dev_q4_0", "Fibo 2.0 Dev Q4_0", "fibo2_dev-Q4_0.gguf", 6_590_251_680, "00fae5c6e930a61c0e3910be0a29049ce129646ea3671814deaa4d079061a11e");
fibo2_gguf!(FIBO2_DEV_Q5_0, "fibo2_dev_q5_0", "Fibo 2.0 Dev Q5_0", "fibo2_dev-Q5_0.gguf", 7_448_117_920, "5fa5b229550120cfa88294b1c934c253e4038e2dad8be308857d3b3d8614c75e");
fibo2_gguf!(FIBO2_DEV_Q8_0, "fibo2_dev_q8_0", "Fibo 2.0 Dev Q8_0", "fibo2_dev-Q8_0.gguf", 10_021_716_640, "ab2f15a15754f315479522b967859fd2a35a0a43aa34d30e3e1f4bd6c8b524fc");
fibo2_gguf!(FIBO2_EDIT_Q4_0, "fibo2_edit_q4_0", "Fibo 2.0 Edit Turbo Q4_0", "fibo2_edit_turbo-Q4_0.gguf", 6_590_251_680, "da3751d4d8496bf01c27ec6e60cf0fbfb1c50a52f070d17ea3a6522c7247d6ac");
fibo2_gguf!(FIBO2_EDIT_Q5_0, "fibo2_edit_q5_0", "Fibo 2.0 Edit Turbo Q5_0", "fibo2_edit_turbo-Q5_0.gguf", 7_448_117_920, "d70b27b2fa7718d9c17b705f2eed28e7cfb9d8e8997e05d13bf7809c75378abe");
fibo2_gguf!(FIBO2_EDIT_Q8_0, "fibo2_edit_q8_0", "Fibo 2.0 Edit Turbo Q8_0", "fibo2_edit_turbo-Q8_0.gguf", 10_021_716_640, "0a05d3b1e7f65012355aef49a72e80ace7dcca5236c7c1bb1ee34ab7e326b20e");

/// Fibo 2.0's image model (Dev, or Edit Turbo when `edit`) and (shared) text encoder for a preset.
/// Not measured on real hardware yet: from the file sizes, with the text encoder in system RAM.
pub fn fibo2_files(p: &Preset, edit: bool) -> (Download, Download) {
    let dit = match (p.min_vram_mib, edit) {
        (v, false) if v >= 20 * 1024 => FIBO2_DEV_Q8_0,
        (v, false) if v >= 14 * 1024 => FIBO2_DEV_Q5_0,
        (_, false) => FIBO2_DEV_Q4_0,
        (v, true) if v >= 20 * 1024 => FIBO2_EDIT_Q8_0,
        (v, true) if v >= 14 * 1024 => FIBO2_EDIT_Q5_0,
        (_, true) => FIBO2_EDIT_Q4_0,
    };
    (dit, krea2_files(p).1)
}

/// The Fibo-only files the catalog knows (found by file name in [`profile_model_downloads`]).
pub const FIBO2_DOWNLOADS: &[Download] = &[FIBO2_DEV_Q4_0, FIBO2_DEV_Q5_0, FIBO2_DEV_Q8_0, FIBO2_EDIT_Q4_0, FIBO2_EDIT_Q5_0, FIBO2_EDIT_Q8_0];

/// Every Krea 2 file the catalog knows (found by file name in [`profile_model_downloads`]).
pub const KREA2_DOWNLOADS: &[Download] = &[KREA2_TURBO_Q4_K_M, KREA2_TURBO_Q8_0, KREA2_TEXT_ENCODER_Q8_0, KREA2_TEXT_ENCODER_Q4_K_M, KREA2_VAE];

/// Name sd-server knows the upscaler by (its file stem in `--hires-upscalers-dir`).
pub const UPSCALER_NAME: &str = "4xNomos2_hq_mosr";
/// Folder of the upscaler, relative to the stable-diffusion.cpp folder.
pub const UPSCALERS_SUBDIR: &str = "models/upscalers";

/// 4xNomos2_hq_mosr by Philip Hofmann (CC BY 4.0), a MoSR model: enlarges results and runs
/// Upscale. Replaced the ESRGAN models on 2026-10-12: more natural skin, hair and text, and
/// ~8x faster than UltraSharp on an RTX 5070 Ti. Bundled with the app (copied into place at
/// start, see `installer::install_bundled`); downloaded from our mirror, then the author's
/// release, only when that copy is missing.
pub const UPSCALER: Download = Download {
    id: "upscaler",
    label: "4xNomos2 MoSR upscaler",
    kind: FileKind::Model,
    url: "https://github.com/GabrieleLozupone/kokon/releases/download/models-1/4xNomos2_hq_mosr.pth",
    fallback_urls: &["https://github.com/Phhofm/models/releases/download/4xNomos2_hq_mosr/4xNomos2_hq_mosr.pth"],
    page: "https://github.com/Phhofm/models/releases/tag/4xNomos2_hq_mosr",
    size: 17_213_494,
    sha256: "c60dbfc7e6f7d27e03517d1bec3f3cbd16e8cd4288eefd1358952f73f8497ddc",
    dest: "models/upscalers/4xNomos2_hq_mosr.pth",
    provides: &[],
    engine_tag: None,
};

/// Fork: face_yolov8s by Bingsu (Apache-2.0, huggingface.co/Bingsu/adetailer), the face finder of
/// Fix faces (face.rs), exported to ONNX by the face-detector-asset workflow (opset 12, 640x640) and
/// published on our releases. Fetched the first time Fix faces runs.
pub const FACE_DETECTOR: Download = Download {
    id: "face_detector",
    label: "Face finder (Fix faces)",
    kind: FileKind::Model,
    url: "https://github.com/sebmue78/kokon-modal/releases/download/assets-face-detector-1/face_yolov8s.onnx",
    fallback_urls: &[],
    page: "https://huggingface.co/Bingsu/adetailer",
    size: 44_958_112,
    sha256: "47968d64536e5dd07367cc91e950b7e2e6a6478a359618c3b6072d32dd00d720",
    dest: "models/face/face_yolov8s.onnx",
    provides: &[],
    engine_tag: None,
};

/// Adobe TrustMark, variant P (MIT code and weights): the invisible AI watermark every result
/// gets (watermark.rs; AI Act Art. 50(2), with the XMP of provenance.rs). Bundled with the app
/// like the upscaler (copied into place at start) so marking never waits for a download; Adobe's
/// model host is the fallback. Pinned by size and SHA-256 (downloaded 2026-11-04).
pub const TRUSTMARK_P_ENCODER: Download = Download {
    id: "trustmark_p_encoder",
    label: "TrustMark P encoder (AI watermark)",
    kind: FileKind::Model,
    url: "https://cai-watermark.adobe.net/watermarking/trustmark-models/encoder_P.onnx",
    fallback_urls: &[],
    page: "https://github.com/adobe/trustmark",
    size: 17_312_208,
    sha256: "053441c9c9f05fc158ccba71c610d9d58fcd2c82d1912bf0ffcee988cf2f74c8",
    dest: "models/watermark/encoder_P.onnx",
    provides: &[],
    engine_tag: None,
};

/// The TrustMark P decoder: reads the watermark (skip an image already marked, "Check an image").
pub const TRUSTMARK_P_DECODER: Download = Download {
    id: "trustmark_p_decoder",
    label: "TrustMark P decoder (AI watermark check)",
    kind: FileKind::Model,
    url: "https://cai-watermark.adobe.net/watermarking/trustmark-models/decoder_P.onnx",
    fallback_urls: &[],
    page: "https://github.com/adobe/trustmark",
    size: 47_400_467,
    sha256: "be6d7c33f8a7b376f179e75f3f7c58ff816a9ac7bb6d37fd0a729a635f624c35",
    dest: "models/watermark/decoder_P.onnx",
    provides: &[],
    engine_tag: None,
};

const ESRGAN_MODELS: &str = "https://huggingface.co/uwg/upscaler/tree/main/ESRGAN";

/// 4x_NMKD-Superscale-SP_178000_G by Nmkd (ESRGAN, WTFPL): the default upscaler since
/// 2026-10-12. Sharper and more natural than UltraSharp on most renders; can draw a faint grid
/// on JPEG blocks and dark areas (`AppConfig::upscale_blend` tones it down).
pub const SUPERSCALE: Download = Download {
    id: "upscaler_superscale",
    label: "Superscale-SP upscaler",
    kind: FileKind::Model,
    url: "https://huggingface.co/uwg/upscaler/resolve/main/ESRGAN/4x_NMKD-Superscale-SP_178000_G.pth",
    fallback_urls: &[],
    page: ESRGAN_MODELS,
    size: 66_958_607,
    sha256: "1d1b0078fe71446e0469d8d4df59e96baa80d83cda600d68237d655830821bcc",
    dest: "models/upscalers/4x_NMKD-Superscale-SP_178000_G.pth",
    provides: &[],
    engine_tag: None,
};

/// 4x-UltraSharp by Kim2091 (ESRGAN, CC BY-NC-SA 4.0: non-commercial): the default before
/// 2026-10-12, now an optional download (very clean, but smooths skin into an AI look and can
/// invent lines).
pub const ULTRASHARP: Download = Download {
    id: "upscaler_ultrasharp",
    label: "UltraSharp upscaler",
    kind: FileKind::Model,
    url: "https://huggingface.co/uwg/upscaler/resolve/main/ESRGAN/4x-UltraSharp.pth",
    fallback_urls: &[],
    page: ESRGAN_MODELS,
    size: 66_961_958,
    sha256: "a5812231fc936b42af08a5edba784195495d303d5b3248c24489ef0c4021fe01",
    dest: "models/upscalers/4x-UltraSharp.pth",
    provides: &[],
    engine_tag: None,
};

/// Fork: the larger Prompt+ writer (Settings → General → Prompt+), opt-in. Gemma 4 12B wrote the best
/// prompts in Kokon Modal's writer test (702 texts, every model and kind of Prompt+, 2026-12-04, RTX 3090,
/// Windows 11): no rule broken against 10 for the built-in Qwen3-VL 8B/4B, and the only writer that
/// read every painted area right; 72-80 tokens/s on CUDA, 10.9 GB of VRAM with its image projector.
/// Kokon's engine writes only with Qwen3-VL, so Gemma runs in llama.cpp's own server, official builds.
pub const LLAMA_TAG: &str = "b12994";
const LLAMA_RELEASE: &str = "https://github.com/ggml-org/llama.cpp/releases/tag/b12994";
/// Folder (under the stable-diffusion.cpp folder) of the writer's engine and model.
pub const WRITER_DIR: &str = "prompt-writer";

// Sizes and SHA-256 of the b12994 assets, hashed after download (2026-12-05).
pub const LLAMA_WIN_CUDA: Download = Download {
    id: "writer_engine_cuda",
    label: "llama.cpp (CUDA)",
    kind: FileKind::Engine,
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12994/llama-b12994-bin-win-cuda-12.4-x64.zip",
    fallback_urls: &[],
    page: LLAMA_RELEASE,
    size: 375_588_184,
    sha256: "126c6cf7d95debfd542614fcc17b0753dabe2c85b1c25d8a66a77413e067bab4",
    dest: "prompt-writer/llama-cuda/llama-b12994-bin-win-cuda-12.4-x64.zip",
    provides: &["prompt-writer/llama-cuda/llama-server.exe", "prompt-writer/llama-cuda/ggml-cuda.dll", "prompt-writer/llama-cuda/mtmd.dll"],
    engine_tag: Some(LLAMA_TAG),
};

/// CUDA 12.4 runtime for the CUDA build (NVIDIA redistributables, from the same release).
pub const LLAMA_WIN_CUDART: Download = Download {
    id: "writer_cuda_runtime",
    label: "CUDA 12 runtime for llama.cpp",
    kind: FileKind::Engine,
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12994/cudart-llama-bin-win-cuda-12.4-x64.zip",
    fallback_urls: &[],
    page: LLAMA_RELEASE,
    size: 391_443_627,
    sha256: "8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6",
    dest: "prompt-writer/llama-cuda/cudart-llama-bin-win-cuda-12.4-x64.zip",
    provides: &["prompt-writer/llama-cuda/cudart64_12.dll", "prompt-writer/llama-cuda/cublas64_12.dll", "prompt-writer/llama-cuda/cublasLt64_12.dll"],
    engine_tag: None,
};

pub const LLAMA_WIN_VULKAN: Download = Download {
    id: "writer_engine_vulkan",
    label: "llama.cpp (Vulkan)",
    kind: FileKind::Engine,
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12994/llama-b12994-bin-win-vulkan-x64.zip",
    fallback_urls: &[],
    page: LLAMA_RELEASE,
    size: 38_597_387,
    sha256: "6daa04a134478f33c2ea53fff10136ebcc20d372bbaab453f6ec7dc68e8b6361",
    dest: "prompt-writer/llama-vulkan/llama-b12994-bin-win-vulkan-x64.zip",
    provides: &["prompt-writer/llama-vulkan/llama-server.exe", "prompt-writer/llama-vulkan/ggml-vulkan.dll", "prompt-writer/llama-vulkan/mtmd.dll"],
    engine_tag: Some(LLAMA_TAG),
};

/// Linux: llama.cpp publishes no CUDA build, so NVIDIA cards use the Vulkan one too.
pub const LLAMA_LINUX_VULKAN: Download = Download {
    id: "writer_engine_vulkan",
    label: "llama.cpp (Vulkan)",
    kind: FileKind::Engine,
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12994/llama-b12994-bin-ubuntu-vulkan-x64.tar.gz",
    fallback_urls: &[],
    page: LLAMA_RELEASE,
    size: 36_508_723,
    sha256: "147b0ea4283bd75a1bce2a09fba0d8668527765812426befdf0aca80efcc42c2",
    dest: "prompt-writer/llama-vulkan/llama-b12994-bin-ubuntu-vulkan-x64.tar.gz",
    provides: &["prompt-writer/llama-vulkan/llama-b12994/llama-server", "prompt-writer/llama-vulkan/llama-b12994/libggml-vulkan.so"],
    engine_tag: Some(LLAMA_TAG),
};

/// Apple Silicon (Metal).
pub const LLAMA_MAC_METAL: Download = Download {
    id: "writer_engine_metal",
    label: "llama.cpp (Metal)",
    kind: FileKind::Engine,
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12994/llama-b12994-bin-macos-arm64.tar.gz",
    fallback_urls: &[],
    page: LLAMA_RELEASE,
    size: 17_067_497,
    sha256: "a77377f3fca27822741380d15297ae9373f5ae3c931f8a7509c1b2439f36e046",
    dest: "prompt-writer/llama-metal/llama-b12994-bin-macos-arm64.tar.gz",
    provides: &["prompt-writer/llama-metal/llama-b12994/llama-server", "prompt-writer/llama-metal/llama-b12994/libggml-metal.dylib"],
    engine_tag: Some(LLAMA_TAG),
};

const GEMMA_PAGE: &str = "https://huggingface.co/unsloth/gemma-4-12b-it-GGUF";

/// Gemma 4 12B instruct, Q4_K_M (Apache-2.0), pinned to the repository's revision of 2026-12-04.
pub const GEMMA4_MODEL: Download = Download {
    id: "writer_gemma4",
    label: "Gemma 4 12B (Prompt+ writer)",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/gemma-4-12b-it-GGUF/resolve/fc034cfff751157913579611efad8462ac1be606/gemma-4-12b-it-Q4_K_M.gguf",
    fallback_urls: &[],
    page: GEMMA_PAGE,
    size: 7_121_861_440,
    sha256: "0a270ec9fe6b34f4a0d33992b6135117b484ebc4766ab76b51d4ae8c457e4c42",
    dest: "prompt-writer/gemma-4-12b-it-Q4_K_M.gguf",
    provides: &[],
    engine_tag: None,
};

/// Gemma 4's image projector: it sees the images (edits, painted areas, Expand, references).
pub const GEMMA4_MMPROJ: Download = Download {
    id: "writer_gemma4_mmproj",
    label: "Gemma 4 image projector",
    kind: FileKind::Model,
    url: "https://huggingface.co/unsloth/gemma-4-12b-it-GGUF/resolve/fc034cfff751157913579611efad8462ac1be606/mmproj-F16.gguf",
    fallback_urls: &[],
    page: GEMMA_PAGE,
    size: 175_115_840,
    sha256: "91f086971e56d7a7d8d39e271873fccdb49541bd259d6e02c401a4f1cb7a219e",
    dest: "prompt-writer/gemma-4-mmproj-F16.gguf",
    provides: &[],
    engine_tag: None,
};

/// The llama.cpp build for this computer and engine choice: CUDA or Vulkan on Windows, Metal on a Mac,
/// Vulkan on Linux.
pub fn llama_downloads(backend: GpuBackend) -> Vec<Download> {
    if cfg!(target_os = "macos") {
        vec![LLAMA_MAC_METAL]
    } else if cfg!(target_os = "linux") {
        vec![LLAMA_LINUX_VULKAN]
    } else if backend == GpuBackend::Cuda {
        vec![LLAMA_WIN_CUDA, LLAMA_WIN_CUDART]
    } else {
        vec![LLAMA_WIN_VULKAN]
    }
}

/// Everything the larger writer needs: its engine, then the model and its image projector.
pub fn writer_downloads(backend: GpuBackend) -> Vec<Download> {
    let mut v = llama_downloads(backend);
    v.extend([GEMMA4_MODEL, GEMMA4_MMPROJ]);
    v
}

/// `llama-server` of the build [`llama_downloads`] picks (its first file is the server).
pub fn llama_server_exe(backend: GpuBackend, sdcpp_dir: &Path) -> PathBuf {
    join_rel(sdcpp_dir, llama_downloads(backend)[0].provides[0])
}

/// Every upscaler model Kokon can install, in the order Settings lists them.
pub const UPSCALER_DOWNLOADS: &[Download] = &[SUPERSCALE, UPSCALER, ULTRASHARP];

/// The download of the upscaler named `name` (file stem).
pub fn upscaler_download(name: &str) -> Option<Download> {
    UPSCALER_DOWNLOADS.iter().copied().find(|d| d.dest.rsplit('/').next().and_then(|f| f.rsplit_once('.')).is_some_and(|(stem, _)| stem == name))
}

/// Upscaler files Settings offers to delete when they are not the selected model (in the
/// app's own folder only).
pub const LEGACY_UPSCALERS: &[&str] = &["models/upscalers/4x-UltraSharp.pth", "models/upscalers/4x_NMKD-Superscale-SP_178000_G.pth"];

/// Hardware presets: which weights to download and how to run them, by VRAM.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    /// Smallest reported VRAM (MiB) this preset is recommended for.
    pub min_vram_mib: u64,
    /// Name on a Mac: the unified memory sizes it is chosen for (through
    /// `planner::unified_memory_planning_mib`), since "12 GB" would read as RAM there.
    pub unified_label: &'static str,
    /// `summary` for a Mac (no "system RAM": it is the same memory).
    pub unified_summary: &'static str,
    /// The image model (a Turbo quantization).
    pub diffusion: Download,
    pub text_encoder: Download,
    pub text_encoder_placement: TextEncoderPlacement,
    /// Free VRAM sd-server leaves out of its budget (`--max-vram -N`). CUDA loads a kernel's code
    /// on first use, outside that budget: on an emulated 8 GB card 1 GiB left too little and the
    /// first job after every start crashed ("shared object initialization failed"); 1.5 GiB ran
    /// clean with the prompt enhancer still fully on the GPU (2026-10-19).
    pub vram_reserve_gib: f32,
    /// Measured on real hardware of this class (otherwise only derived).
    pub verified: bool,
    pub summary: &'static str,
}

/// Ordered by VRAM. Cards report a bit less than their nominal size (16 GB → 16303 MiB),
/// so thresholds sit between classes.
pub const PRESETS: &[Preset] = &[
    // Beta (0.9.3): the 12 GB files, with the planner's smaller working sizes. Emulated 8 GB on a
    // 5070 Ti ran every mode without running out of memory (2026-10-14); users report it works
    // on an RTX 3060 Ti and an RTX 5050 Laptop (1–2 min per edit). Not offered on Macs, whose
    // 16 GB models plan below this and stay on the 12 GB preset's Mac name.
    Preset {
        id: "8gb",
        label: "8 GB (beta)",
        unified_label: "",
        unified_summary: "",
        min_vram_mib: 0,
        diffusion: TURBO_Q4_K_M,
        text_encoder: TEXT_ENCODER_Q4_K_M,
        text_encoder_placement: TextEncoderPlacement::Ram,
        vram_reserve_gib: 1.5,
        verified: false,
        summary: "4-bit model; text encoder in system RAM; images of about 1 megapixel",
    },
    Preset {
        id: "12gb",
        label: "12 GB",
        unified_label: "16–24 GB Mac",
        unified_summary: "4-bit image model and text encoder; images of about 1–1.5 megapixels",
        min_vram_mib: 10 * 1024,
        diffusion: TURBO_Q4_K_M,
        text_encoder: TEXT_ENCODER_Q4_K_M,
        text_encoder_placement: TextEncoderPlacement::Ram,
        vram_reserve_gib: 1.0,
        verified: true,
        summary: "4-bit model; text encoder in system RAM; smaller working sizes",
    },
    Preset {
        id: "16gb",
        label: "16 GB",
        unified_label: "32–36 GB Mac",
        unified_summary: "4-bit image model and text encoder; native 2K for Quality",
        min_vram_mib: 14 * 1024,
        diffusion: TURBO_Q4_K_M,
        text_encoder: TEXT_ENCODER_Q4_K_M,
        text_encoder_placement: TextEncoderPlacement::Ram,
        vram_reserve_gib: 1.0,
        verified: true,
        summary: "4-bit model; text encoder in system RAM; native 2K for Quality",
    },
    Preset {
        id: "24gb",
        label: "24 GB",
        unified_label: "48 GB Mac",
        unified_summary: "4-bit image model and text encoder; larger edits fit",
        min_vram_mib: 20 * 1024,
        diffusion: TURBO_Q4_K_M,
        text_encoder: TEXT_ENCODER_Q4_K_M,
        text_encoder_placement: TextEncoderPlacement::Ram,
        vram_reserve_gib: 1.0,
        verified: false,
        summary: "4-bit model; text encoder in system RAM; larger edits fit",
    },
    Preset {
        id: "32gb",
        label: "32 GB+",
        unified_label: "64 GB+ Mac",
        unified_summary: "4-bit image model and 8-bit text encoder",
        min_vram_mib: 28 * 1024,
        diffusion: TURBO_Q4_K_M,
        text_encoder: TEXT_ENCODER_Q8_0,
        text_encoder_placement: TextEncoderPlacement::Ram,
        vram_reserve_gib: 1.0,
        verified: false,
        summary: "4-bit model and 8-bit text encoder",
    },
];

pub const DEFAULT_PRESET: &str = "16gb";

pub fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

impl Preset {
    /// Offered on this kind of memory: presets without a Mac name are for graphics cards only.
    pub fn offered(&self, unified: bool) -> bool {
        !unified || !self.unified_label.is_empty()
    }
}

/// The preset for a card with `vram_mib` (None: unknown GPU → the 16 GB default); `unified`
/// for a Mac's planning memory. Below every threshold, the smallest preset offered.
pub fn recommended_preset(vram_mib: Option<u64>, unified: bool) -> &'static Preset {
    let offered = || PRESETS.iter().filter(move |p| p.offered(unified));
    match vram_mib {
        Some(v) => offered().rev().find(|p| v >= p.min_vram_mib).or_else(|| offered().next()).unwrap(),
        None => preset(DEFAULT_PRESET).unwrap(),
    }
}

/// Everything a preset needs on `backend` in `sdcpp_dir`, in download order (small, essential
/// files first). Superscale-SP is the default upscaler on PCs only (on Metal it takes minutes
/// per image).
pub fn downloads_for(p: &Preset, backend: GpuBackend, sdcpp_dir: &Path) -> Vec<Download> {
    let mut v = engine_downloads(backend);
    v.push(UPSCALER);
    v.extend([TRUSTMARK_P_ENCODER, TRUSTMARK_P_DECODER]);
    if backend != GpuBackend::Metal {
        v.push(SUPERSCALE);
    }
    v.extend([official_vae(sdcpp_dir), VISION_PROJECTOR, p.text_encoder, official_dit(p, sdcpp_dir)]);
    v
}

/// The model files a profile can download: official files it points to that are not there
/// (a piece the user chose to download, or an official file deleted from their folder), each
/// saved where the profile expects it. Existing files are never replaced, whatever their name.
pub fn profile_model_downloads(profile: &crate::config::ModelProfile) -> Vec<Download> {
    let qwen = [TURBO_Q4_K_M, TURBO_Q4_K, TURBO_F16, VAE, VAE_ORIGINAL, TEXT_ENCODER_Q4_K_M, TEXT_ENCODER_Q8_0, VISION_PROJECTOR];
    let official: Vec<Download> =
        qwen.into_iter().chain(KREA2_DOWNLOADS.iter().copied()).chain(MOSS_DOWNLOADS.iter().copied()).chain(FLUX3_DOWNLOADS.iter().copied()).chain(FIBO2_DOWNLOADS.iter().copied()).chain(OMNI_DOWNLOADS.iter().copied()).chain(JUGGERNAUT_DOWNLOADS.iter().copied()).chain(MOSS_FRAME_DOWNLOADS.iter().copied()).chain(SENSENOVA_DOWNLOADS.iter().copied()).chain(MINIMAX_H3_DOWNLOADS.iter().copied()).chain(IDEOGRAM46_DOWNLOADS.iter().copied()).collect();
    profile
        .files()
        .into_iter()
        .filter(|(_, p, _)| !p.exists())
        .filter_map(|(_, p, _)| {
            let name = p.file_name()?.to_string_lossy().to_string();
            official.iter().find(|d| d.file_name().eq_ignore_ascii_case(&name)).map(|d| d.at(p))
        })
        .collect()
}

/// Everything a user profile needs on `backend`: the engine, the upscalers, then the model
/// files of [`profile_model_downloads`]. The official profile uses [`downloads_for`].
pub fn downloads_for_profile(profile: &crate::config::ModelProfile, backend: GpuBackend) -> Vec<Download> {
    let mut v = engine_downloads(backend);
    v.push(UPSCALER);
    v.extend([TRUSTMARK_P_ENCODER, TRUSTMARK_P_DECODER]);
    if backend != GpuBackend::Metal {
        v.push(SUPERSCALE);
    }
    v.extend(profile_model_downloads(profile));
    // Fork: Omni's Turbo LoRA comes with it (set up in the LoRA library when the install is done).
    if profile.model == crate::config::QWEN_OMNI {
        v.push(OMNI_TURBO_LORA);
    }
    v
}

/// Folder a zip is extracted into: the folder of its `dest`.
pub fn zip_dir(d: &Download, sdcpp_dir: &Path) -> PathBuf {
    d.path(sdcpp_dir).parent().map(Path::to_path_buf).unwrap_or_else(|| sdcpp_dir.to_path_buf())
}

/// Message shown when a download keeps failing (moved link, changed file, server down).
pub fn manual_download_hint(d: &Download, sdcpp_dir: &Path) -> String {
    let target = if d.is_zip() { format!("extract it into {}", zip_dir(d, sdcpp_dir).display()) } else { format!("save it as {}", d.path(sdcpp_dir).display()) };
    format!(
        "Download {} by hand from {} and {target}, then press Check again. Please also open an issue at {ISSUES_URL} so the link can be fixed.",
        d.label, d.page
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_follow_vram() {
        assert_eq!(recommended_preset(Some(12_288), false).id, "12gb");
        assert_eq!(recommended_preset(Some(11_264), false).id, "12gb", "RTX 2080 Ti");
        assert_eq!(recommended_preset(Some(10_240), false).id, "12gb", "RTX 3080 10 GB");
        assert_eq!(recommended_preset(Some(8_188), false).id, "8gb");
        assert_eq!(recommended_preset(Some(6_144), false).id, "8gb", "smaller cards get the lightest preset");
        assert_eq!(recommended_preset(Some(16_303), false).id, "16gb");
        assert_eq!(recommended_preset(Some(24_564), false).id, "24gb");
        assert_eq!(recommended_preset(Some(32_607), false).id, "32gb");
        assert_eq!(recommended_preset(Some(49_140), false).id, "32gb");
        assert_eq!(recommended_preset(None, false).id, "16gb");
        // Macs never get the graphics-card-only 8 GB preset.
        assert_eq!(recommended_preset(Some(5_000), true).id, "12gb");
        assert!(!preset("8gb").unwrap().offered(true) && preset("12gb").unwrap().offered(true));
    }

    #[test]
    fn catalog_is_well_formed() {
        let all = [ENGINE_CUDA, CUDA_RUNTIME, ENGINE_VULKAN, ENGINE_METAL, TURBO_Q4_K_M, TURBO_Q4_K, VAE, VAE_ORIGINAL, TEXT_ENCODER_Q4_K_M, TEXT_ENCODER_Q8_0, VISION_PROJECTOR, UPSCALER, SUPERSCALE, ULTRASHARP];
        for d in all {
            assert!(d.urls().all(|u| u.starts_with("https://")), "{}", d.id);
            assert_eq!(d.sha256.len(), 64, "{}", d.id);
            assert!(d.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{}", d.id);
            assert!(d.size > 0);
            assert!(!d.dest.contains('\\') && d.provides.iter().all(|f| !f.contains('\\')), "portable paths: {}", d.id);
            assert_eq!(d.is_zip(), d.kind == FileKind::Engine, "{}", d.id);
        }
        // Every engine build is marked with this release; the unchanged CUDA runtime is not.
        for d in [ENGINE_CUDA, ENGINE_VULKAN, ENGINE_METAL] {
            assert_eq!(d.engine_tag, Some(ENGINE_TAG), "{}", d.id);
            let commit = ENGINE_TAG.rsplit('-').next().unwrap();
            assert!(d.url.contains(&format!("-{commit}")), "{}", d.id);
        }
        assert_eq!(CUDA_RUNTIME.engine_tag, None);
        // sd-server finds the upscaler by file stem in the upscalers folder.
        assert_eq!(UPSCALER.dest, format!("{UPSCALERS_SUBDIR}/{UPSCALER_NAME}.pth"));
        assert_eq!(UPSCALER.urls().count(), 2, "mirror, then the author's release");
        assert!(LEGACY_UPSCALERS.iter().all(|f| f.starts_with(UPSCALERS_SUBDIR) && *f != UPSCALER.dest));
        // Every model offered in Settings can be installed, except the plain resize.
        for (name, _) in crate::config::UPSCALER_CHOICES {
            assert_eq!(upscaler_download(name).is_some(), *name != crate::config::LANCZOS, "{name}");
        }
        assert_eq!(upscaler_download(crate::config::UPSCALER_CHOICES[0].0).unwrap().id, "upscaler_superscale");
        let metal = downloads_for(&PRESETS[0], GpuBackend::Metal, Path::new("new"));
        assert!(metal.iter().all(|d| d.id != "upscaler_superscale"), "Macs default to Lanczos: no Superscale download");
        for p in PRESETS {
            let cuda = downloads_for(p, GpuBackend::Cuda, Path::new("new"));
            assert_eq!(cuda.len(), 10);
            assert!(cuda.iter().any(|d| d.id == "upscaler") && cuda.iter().any(|d| d.id == "upscaler_superscale"), "MoSR (bundled) and the default model");
            let vk = downloads_for(p, GpuBackend::Vulkan, Path::new("new"));
            assert_eq!(vk.len(), 9);
            assert!(vk.iter().all(|d| d.id != "engine_cuda" && d.id != "cuda_runtime"));
        }
    }

    fn manifest(n: u32) -> EngineManifest {
        let asset = |f: &str| ManifestAsset {
            url: format!("{ENGINE_REPO}/releases/download/kokon-{n}-abcdef0/sd-kokon-abcdef0-bin-{f}.zip"),
            size: 1,
            sha256: "0".repeat(64),
        };
        EngineManifest {
            kokon: Some(KokonEngines {
                tag: format!("kokon-{n}-abcdef0"),
                min_app: "0.10.0".into(),
                win_cuda: asset("win-cuda12-x64"),
                win_vulkan: asset("win-vulkan-x64"),
                linux_cuda: asset("Linux-Ubuntu-22.04-x86_64-cuda12"),
                linux_vulkan: asset("Linux-Ubuntu-22.04-x86_64-vulkan"),
                macos: asset("Darwin-macOS-15.0-universal"),
            }),
        }
    }

    fn edit(n: u32, f: impl FnOnce(&mut KokonEngines)) -> EngineManifest {
        let mut m = manifest(n);
        f(m.kokon.as_mut().unwrap());
        m
    }

    #[test]
    fn engine_manifest_overrides_only_newer_releases() {
        let _guard = ENGINE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(release_number(ENGINE_TAG), Some(1178));
        assert_eq!(apply_engine_release(&manifest(1178), "0.10.0"), Ok(false), "same as built in");
        assert_eq!(engine_tag(), ENGINE_TAG);
        assert_eq!(apply_engine_release(&manifest(1200), "0.9.4"), Ok(false), "too old an app");
        assert_eq!(apply_engine_release(&manifest(1200), "0.10.0"), Ok(true));
        assert_eq!(engine_tag(), "kokon-1200-abcdef0");
        let cuda = &engine_downloads(GpuBackend::Cuda);
        assert_eq!(cuda[0].engine_tag, Some("kokon-1200-abcdef0"));
        assert_eq!(cuda[0].provides, ENGINE_CUDA.provides);
        assert!(cuda[0].page.ends_with("/kokon-1200-abcdef0"));
        assert_eq!(cuda[1].id, "cuda_runtime");
        let vulkan = engine_downloads(GpuBackend::Vulkan)[0];
        if cfg!(target_os = "linux") {
            assert_eq!(cuda[0].dest, "sd-kokon-abcdef0-bin-Linux-Ubuntu-22.04-x86_64-cuda12.zip");
            assert_eq!(vulkan.dest, "engine-vulkan/sd-kokon-abcdef0-bin-Linux-Ubuntu-22.04-x86_64-vulkan.zip");
        } else {
            assert_eq!(cuda[0].dest, "sd-kokon-abcdef0-bin-win-cuda12-x64.zip");
            assert_eq!(vulkan.dest, "engine-vulkan/sd-kokon-abcdef0-bin-win-vulkan-x64.zip");
        }
        assert_eq!(engine_downloads(GpuBackend::Metal)[0].dest, "engine-metal/sd-kokon-abcdef0-bin-Darwin-macOS-15.0-universal.zip");
        // Only that release's downloads in the fork, with a real hash; any bad build rejects it all.
        assert!(apply_engine_release(&edit(1201, |k| k.win_cuda.url = "https://example.com/sd.zip".into()), "0.10.0").is_err());
        assert!(apply_engine_release(&edit(1201, |k| k.macos.sha256 = "xyz".into()), "0.10.0").is_err());
        let other_commit = format!("{ENGINE_REPO}/releases/download/kokon-1201-abcdef0/sd-kokon-1234567-bin-win-vulkan-x64.zip");
        assert!(apply_engine_release(&edit(1201, |k| k.linux_vulkan.url = other_commit), "0.10.0").is_err(), "another commit's build");
        assert!(apply_engine_release(&edit(1201, |k| k.tag = "master-1201-abcdef0".into()), "0.10.0").is_err());
        assert_eq!(engine_tag(), "kokon-1200-abcdef0", "a bad manifest keeps the last good release");
        // An app that pins a newer engine drops an older manifest release.
        assert_eq!(apply_engine_release(&manifest(980), "0.10.0"), Ok(false));
        assert_eq!(engine_tag(), ENGINE_TAG);
        // engine.json as published: the upstream keys for apps up to 0.9.4 next to Kokon's.
        let json = include_str!("../../../engine.json");
        let m: EngineManifest = serde_json::from_str(json).unwrap();
        assert!(apply_engine_release(&m, "0.10.0").is_ok());
        assert_eq!(apply_engine_release(&EngineManifest::default(), "0.10.0"), Ok(false));
        assert_eq!(engine_tag(), ENGINE_TAG);
    }

    #[test]
    fn published_engine_json_matches_the_built_in_pins() {
        // engine.json on master and the app's pins name the same release and the same files, so a
        // release never ships pins its own manifest disagrees with.
        let m: EngineManifest = serde_json::from_str(include_str!("../../../engine.json")).unwrap();
        let k = m.kokon.expect("engine.json has a kokon entry");
        assert_eq!(k.tag, ENGINE_TAG);
        assert!(version_tuple(env!("CARGO_PKG_VERSION")) >= version_tuple(&k.min_app), "min_app {} above this app", k.min_app);
        assert_eq!((k.macos.size, k.macos.sha256.as_str()), (MACOS_METAL_SIZE, MACOS_METAL_SHA256));
        assert_eq!(k.macos.url, ENGINE_METAL.url);
        #[cfg(not(target_os = "linux"))]
        {
            assert_eq!((k.win_cuda.url.as_str(), k.win_cuda.size, k.win_cuda.sha256.as_str()), (ENGINE_CUDA.url, WIN_CUDA_SIZE, WIN_CUDA_SHA256));
            assert_eq!((k.win_vulkan.url.as_str(), k.win_vulkan.size, k.win_vulkan.sha256.as_str()), (ENGINE_VULKAN.url, WIN_VULKAN_SIZE, WIN_VULKAN_SHA256));
        }
        #[cfg(target_os = "linux")]
        {
            assert_eq!((k.linux_cuda.url.as_str(), k.linux_cuda.size, k.linux_cuda.sha256.as_str()), (ENGINE_CUDA.url, LINUX_CUDA_SIZE, LINUX_CUDA_SHA256));
            assert_eq!((k.linux_vulkan.url.as_str(), k.linux_vulkan.size, k.linux_vulkan.sha256.as_str()), (ENGINE_VULKAN.url, LINUX_VULKAN_SIZE, LINUX_VULKAN_SHA256));
        }
    }

    #[test]
    fn engines_of_another_release_need_updating() {
        let dir = tempfile::tempdir().unwrap();
        for f in ENGINE_CUDA.provides.iter().chain(CUDA_RUNTIME.provides) {
            std::fs::write(join_rel(dir.path(), f), b"x").unwrap();
        }
        assert!(!ENGINE_CUDA.is_present(dir.path()), "an engine without the marker is from an older release");
        assert!(CUDA_RUNTIME.is_present(dir.path()), "the runtime needs no marker");
        std::fs::write(dir.path().join(ENGINE_MARKER), "kokon-old").unwrap();
        assert!(!ENGINE_CUDA.is_present(dir.path()));
        ENGINE_CUDA.write_tag(dir.path()).unwrap();
        assert_eq!(ENGINE_CUDA.installed_tag(dir.path()).as_deref(), Some(ENGINE_TAG));
        assert!(ENGINE_CUDA.is_present(dir.path()));
        // Each build has its own marker: the CUDA one does not count for Vulkan.
        std::fs::create_dir_all(dir.path().join("engine-vulkan")).unwrap();
        for f in ENGINE_VULKAN.provides {
            std::fs::write(join_rel(dir.path(), f), b"x").unwrap();
        }
        assert!(!ENGINE_VULKAN.is_present(dir.path()));
        ENGINE_VULKAN.write_tag(dir.path()).unwrap();
        assert!(dir.path().join("engine-vulkan").join(ENGINE_MARKER).is_file());
        assert!(ENGINE_VULKAN.is_present(dir.path()));
    }

    #[test]
    fn user_profiles_download_only_missing_official_files() {
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join("own");
        std::fs::create_dir_all(&own).unwrap();
        // The user's diffusion model is there; the VAE is the official file (deleted, or chosen
        // to download); the text encoder is the user's own and missing (a drive not connected).
        std::fs::write(own.join("turbo_int8.safetensors"), b"x").unwrap();
        let vae = own.join(VAE.file_name());
        let p = crate::config::ModelProfile::user(own.join("turbo_int8.safetensors"), vae.clone(), own.join("mine.safetensors"), Some(dir.path().join("dl").join(VISION_PROJECTOR.file_name())));
        let models = profile_model_downloads(&p);
        assert_eq!(models.iter().map(|d| d.id).collect::<Vec<_>>(), ["vae", "vision_projector"], "own files are never downloaded");
        assert_eq!(models[0].path(Path::new("ignored")), vae, "saved where the profile expects it");
        assert_eq!(models[1].path(dir.path()), dir.path().join("dl").join(VISION_PROJECTOR.file_name()));
        assert_eq!((models[0].size, models[0].sha256), (VAE.size, VAE.sha256));
        // An official name with other content (wrong size) is the user's file: never replaced.
        std::fs::write(&vae, b"mine").unwrap();
        assert_eq!(profile_model_downloads(&p).len(), 1);
        let all = downloads_for_profile(&p, GpuBackend::Vulkan);
        assert_eq!(all.iter().map(|d| d.id).collect::<Vec<_>>(), ["engine_vulkan", "upscaler", "trustmark_p_encoder", "trustmark_p_decoder", "upscaler_superscale", "vision_projector"]);
    }

    #[test]
    fn texture_fix_vae_replaces_the_original_only_once_downloaded() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(join_rel(d, MODEL_SUBDIR)).unwrap();
        let fill = |f: Download| std::fs::File::create(f.path(d)).unwrap().set_len(f.size).unwrap();
        let mut cfg = crate::config::AppConfig { sdcpp_dir: d.to_path_buf(), ..Default::default() };
        cfg.normalize();
        // A new install gets the texture fix.
        assert_eq!(official_vae(d).id, "vae");
        assert_eq!(cfg.profile().vae, VAE.path(d));
        // An earlier install keeps its original VAE until the user accepts the new one.
        fill(VAE_ORIGINAL);
        cfg.normalize();
        assert_eq!(official_vae(d).id, "vae_original");
        assert_eq!(cfg.profile().vae, VAE_ORIGINAL.path(d));
        assert!(downloads_for(preset("16gb").unwrap(), GpuBackend::Cuda, d).iter().all(|x| x.id != "vae"), "never downloaded uninvited");
        assert_eq!(unused_original_vae(&cfg), None, "in use");
        // Once downloaded, the official files switch and the original can go.
        fill(VAE);
        cfg.normalize();
        assert_eq!(cfg.profile().vae, VAE.path(d));
        assert_eq!(unused_original_vae(&cfg), Some(VAE_ORIGINAL.path(d)));
        // ...unless the user's own profile points to it.
        cfg.set_user_files(crate::config::ModelProfile::user(d.join("m.gguf"), VAE_ORIGINAL.path(d), d.join("te.gguf"), None));
        assert_eq!(unused_original_vae(&cfg), None);
        assert!(!cfg.uses_improved_vae());
        // Accepting it moves that profile to the app's copy; the user's file is never deleted
        // (only the app's folder is cleaned, and only files no profile uses).
        cfg.use_improved_vae();
        assert!(cfg.uses_improved_vae());
        assert_eq!(cfg.profile().vae, VAE.path(d));
        assert_eq!(unused_original_vae(&cfg), Some(VAE_ORIGINAL.path(d)));
    }

    #[test]
    fn q4_k_m_replaces_the_q4_k_only_once_accepted() {
        use crate::config::{AppConfig, ModelProfile};
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(join_rel(d, MODEL_SUBDIR)).unwrap();
        let fill = |f: Download| std::fs::File::create(f.path(d)).unwrap().set_len(f.size).unwrap();
        let mut cfg = AppConfig { sdcpp_dir: d.to_path_buf(), ..Default::default() };
        cfg.normalize();
        // A new install gets the Q4_K_M on every preset, and nothing is offered.
        for p in PRESETS {
            assert_eq!(official_dit(p, d).id, "turbo_q4_k_m", "{}", p.id);
            assert!(downloads_for(p, GpuBackend::Cuda, d).iter().any(|x| x.id == "turbo_q4_k_m"));
        }
        assert_eq!(cfg.profile().diffusion_model, TURBO_Q4_K_M.path(d));
        assert_eq!(dit_update(&cfg), None);
        // An earlier install keeps its Q4_K until the user accepts (postponing changes nothing),
        // and no preset or engine update downloads the Q4_K_M uninvited.
        fill(TURBO_Q4_K);
        cfg.normalize();
        assert_eq!(cfg.profile().diffusion_model, TURBO_Q4_K.path(d));
        assert_eq!(cfg.profile().display_name, "Qwen-Image 2.1 Turbo Q4_K (official)");
        for p in PRESETS {
            assert!(downloads_for(p, GpuBackend::Vulkan, d).iter().all(|x| x.id != "turbo_q4_k_m"), "{}", p.id);
        }
        assert_eq!(dit_update(&cfg), Some(DitUpdate::Official));
        assert_eq!(unused_old_dit(&cfg), None, "in use");
        // An unfinished download changes nothing and deletes nothing.
        std::fs::write(TURBO_Q4_K_M.path(d), b"part").unwrap();
        cfg.use_new_dit();
        assert_eq!(cfg.profile().diffusion_model, TURBO_Q4_K.path(d));
        assert_eq!(unused_old_dit(&cfg), None);
        // Once downloaded and verified, the official files switch and the Q4_K can go.
        fill(TURBO_Q4_K_M);
        cfg.use_new_dit();
        assert_eq!(cfg.profile().diffusion_model, TURBO_Q4_K_M.path(d));
        assert_eq!(cfg.profile().display_name, "Qwen-Image 2.1 Turbo Q4_K_M (official)");
        assert_eq!(dit_update(&cfg), None);
        assert_eq!(unused_old_dit(&cfg), Some(TURBO_Q4_K.path(d)));
        // ...unless a profile of the user's points to it.
        cfg.set_user_files(ModelProfile::user(TURBO_Q4_K.path(d), VAE.path(d), d.join("te.gguf"), None));
        assert_eq!(unused_old_dit(&cfg), None);
    }

    #[test]
    fn own_files_only_get_a_suggestion() {
        use crate::config::{AppConfig, ModelProfile};
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("sd");
        std::fs::create_dir_all(join_rel(&d, MODEL_SUBDIR)).unwrap();
        let mine = dir.path().join("elsewhere").join("my turbo.gguf");
        std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
        std::fs::write(&mine, b"the user's Q4_K").unwrap();
        let is_old = |p: &Path| p == mine;
        let mut cfg = AppConfig { sdcpp_dir: d.clone(), ..Default::default() };
        let own = |dit: &Path| ModelProfile::user(dit.to_path_buf(), dir.path().join("vae.safetensors"), dir.path().join("te.gguf"), None);
        // Their file is the old Q4_K (any name, any folder): a suggestion.
        cfg.set_user_files(own(&mine));
        assert_eq!(dit_update_with(&cfg, is_old), Some(DitUpdate::Own));
        // Already the Q4_K_M, or any other file: their choice, no offer.
        cfg.set_user_files(own(&dir.path().join("qwen-image-2.1-turbo-Q4_K_M.gguf")));
        assert_eq!(dit_update_with(&cfg, is_old), None);
        cfg.set_user_files(own(&dir.path().join("qwen_image_2.1_turbo-Q8_0.gguf")));
        assert_eq!(dit_update_with(&cfg, is_old), None);
        // Accepted: the profile points to the app's copy; their file stays where it is and is
        // never a candidate for deletion.
        cfg.set_user_files(own(&mine));
        std::fs::File::create(TURBO_Q4_K_M.path(&d)).unwrap().set_len(TURBO_Q4_K_M.size).unwrap();
        cfg.use_new_dit();
        assert_eq!(cfg.active_profile, crate::config::USER_PROFILE_ID);
        assert_eq!(cfg.profile().diffusion_model, TURBO_Q4_K_M.path(&d));
        assert_eq!(dit_update_with(&cfg, is_old), None);
        assert!(mine.is_file());
        assert_eq!(unused_old_dit(&cfg), None);
    }

    #[test]
    fn presence_checks() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!VAE.is_present(dir.path()));
        std::fs::create_dir_all(join_rel(dir.path(), MODEL_SUBDIR)).unwrap();
        std::fs::write(VAE.path(dir.path()), b"short").unwrap();
        assert!(!VAE.is_present(dir.path()), "a partial file is not installed");
        for f in ENGINE_CUDA.provides {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        ENGINE_CUDA.write_tag(dir.path()).unwrap();
        assert!(ENGINE_CUDA.is_present(dir.path()));
        let hint = manual_download_hint(&ENGINE_CUDA, dir.path());
        assert!(hint.contains("extract it into") && hint.contains(ISSUES_URL));
        // The Vulkan build lives in its own folder: the CUDA files don't count for it.
        assert!(!ENGINE_VULKAN.is_present(dir.path()));
        std::fs::create_dir_all(dir.path().join("engine-vulkan")).unwrap();
        for f in ENGINE_VULKAN.provides {
            std::fs::write(join_rel(dir.path(), f), b"x").unwrap();
        }
        ENGINE_VULKAN.write_tag(dir.path()).unwrap();
        assert!(ENGINE_VULKAN.is_present(dir.path()));
        let mut cfg = crate::config::AppConfig::default();
        cfg.sdcpp_dir = dir.path().to_path_buf();
        cfg.gpu_backend = GpuBackend::Vulkan;
        if !cfg!(target_os = "macos") {
            // The Vulkan build is a Windows or Linux download (no Mac one).
            assert_eq!(cfg.server_exe(), join_rel(dir.path(), ENGINE_VULKAN.provides[0]), "installer and launcher agree on the path");
        }
        cfg.gpu_backend = GpuBackend::Metal;
        if !cfg!(windows) {
            assert_eq!(cfg.server_exe(), join_rel(dir.path(), ENGINE_METAL.provides[0]));
        }
        assert!(manual_download_hint(&ENGINE_VULKAN, dir.path()).contains("engine-vulkan"));
    }

    #[test]
    fn prompt_writer_downloads_are_pinned_and_kept_together() {
        for b in [GpuBackend::Cuda, GpuBackend::Vulkan, GpuBackend::Metal] {
            let d = writer_downloads(b);
            assert_eq!(d.last().map(|x| x.id), Some(GEMMA4_MMPROJ.id));
            let engine = &d[0];
            assert_eq!(engine.engine_tag, Some(LLAMA_TAG), "an engine of another release is replaced");
            assert!(engine.url.contains(&format!("/download/{LLAMA_TAG}/")) && engine.file_name().contains(LLAMA_TAG));
            for x in &d {
                assert!(x.dest.starts_with(WRITER_DIR) && x.provides.iter().all(|p| p.starts_with(WRITER_DIR)), "{}", x.id);
                assert_eq!(x.sha256.len(), 64);
                // The archives are extracted next to their files.
                if x.is_zip() {
                    let dir = x.dest.rsplit_once('/').unwrap().0;
                    assert!(x.provides.iter().all(|p| p.starts_with(dir)), "{}", x.id);
                }
            }
            let exe = llama_server_exe(b, Path::new("/k"));
            assert!(exe.ends_with(if cfg!(windows) || (!cfg!(target_os = "linux") && !cfg!(target_os = "macos")) { "llama-server.exe" } else { "llama-server" }));
        }
        // The model is pinned to a revision, not to `main`.
        assert!(GEMMA4_MODEL.url.contains("/resolve/fc034cf") && GEMMA4_MMPROJ.url.contains("/resolve/fc034cf"));
        // Windows' CUDA build and its runtime share one folder (the DLLs next to llama-server.exe).
        assert_eq!(LLAMA_WIN_CUDA.dest.rsplit_once('/').unwrap().0, LLAMA_WIN_CUDART.dest.rsplit_once('/').unwrap().0);
    }
}
