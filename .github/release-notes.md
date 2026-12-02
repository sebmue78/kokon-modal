**Kokon Modal 1.0: a new engine, built by this fork, and MiniMax H3 Image.**

- **New engine: current stable-diffusion.cpp.** Kokon Modal now builds its own engine
  ([sebmue78/stable-diffusion.cpp](https://github.com/sebmue78/stable-diffusion.cpp)): upstream
  stable-diffusion.cpp as of late November 2026 (Kokon's engine was from October), with Kokon's patches carried
  over (Prompt+ text writing, the upscaler, edits). The app downloads it once after the update, for Windows
  (CUDA, Vulkan) and macOS 15+.
  - Faster, measured on an RTX 3090 (Windows 11, Qwen-Image 2.1 Turbo, 1024×1024), old engine → new:
    first image after start 22.9 → 16.2 s, each image after 12.2 → 11.2 s, edit 19.4 → 15.9 s, Prompt+
    99–107 → 113–115 tokens per second for text and 90 → 94 with an image. Same images for the same seed
    (small differences in fine detail).
  - CUDA graphs are on in the CUDA build: without them Prompt+ wrote at half the speed.
  - Memory: about the same; Prompt+ with an image needs up to 1.9 GB more graphics memory than before
    (14.7 instead of 12.8 GB on the RTX 3090). If a 12 or 16 GB card now runs out of memory there, please
    report it.
  - Engine updates now come from this repository's `engine.json`, not from Kokon's.
- **New model: MiniMax H3 Image (experimental, untested).** Large, detailed new images from text at 4 to
  9 MP, 6 steps without CFG. Choose it in the model menu at the top; it downloads the first time (about
  33 GB: the image model, 9 to 22 GB chosen for your card, an 18.2 GB text encoder kept in system memory, a
  1.2 GB decoder). Text to image only for now. Prompt+ writes the detailed English description MiniMax asks
  for, with another installed model (Qwen-Image 2.1 first).
  - **Please note:** MiniMax's licence does not allow the model's use in the European Union, the United
    Kingdom, South Korea or the USA, so the Kokon Modal team has not run it. Kokon Modal blocks nothing: read
    the [MiniMax H3 Image Community License](https://huggingface.co/MiniMaxAI/MiniMax-H3-Image/blob/main/LICENSE)
    and check whether you may use it where you are. The app shows this before the download. Reports from
    users outside those territories are welcome.
- **Mac:** the new engine is in the Mac app too (macOS 15+). On Macs with 16 GB or more,
  Qwen-Image 2.1 keeps running on Kokon's own Mac engine (GPU, matrix unit and Neural Engine together; its
  matrix products already run as fast as Apple's MLX on the Mac it was measured on, so there is no separate
  MLX build). The new
  stable-diffusion.cpp engine runs the other models, LoRAs and smaller Macs. It was built on GitHub's Intel
  Macs (one engine for Intel and Apple Silicon) and start-tested there, but not yet on an Apple Silicon Mac:
  reports are welcome.
- Version numbers: 1.0 starts Kokon Modal's own count (1.0.1039 = 1.0, build 39); until now they followed
  Kokon's (0.12.1038). Updates from 0.12 work as before.
