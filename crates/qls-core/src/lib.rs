pub mod catalog;
pub mod config;
pub mod diagnostics;
pub mod engine;
pub mod enhancer;
pub mod engine_manifest;
pub mod error;
pub mod examples;
pub mod face;
pub mod layers_plus;
pub mod geometry;
pub mod gguf_head;
pub mod hdr;
pub mod heif;
pub mod imaging;
pub mod installer;
pub mod int8_gguf;
pub mod layout;
pub mod lora;
pub mod lora_suggest;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod glibc_compat;
pub mod lut;
pub mod matting;
pub mod mac_bench;
pub mod modelfile;
pub mod onnx;
pub mod paths;
pub mod pipeline;
pub mod planner;
pub mod process;
pub mod projects;
pub mod provenance;
pub mod remote;
pub mod scene;
pub mod sdcpp;
pub mod speed;
pub mod store;
pub mod watermark;
pub mod wic;
pub mod writer;

#[cfg(test)]
mod krea2_tests;
#[cfg(test)]
mod moss_tests;
#[cfg(test)]
mod flux3_tests;
#[cfg(test)]
mod fibo2_tests;
#[cfg(test)]
mod sensenova_tests;
#[cfg(test)]
mod minimax_tests;
#[cfg(test)]
mod ideogram_tests;
