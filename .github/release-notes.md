**Kokon Modal 1.0 update: Vulkan fixed for Prompt+, MiniMax H3 without the grid pattern.**

- **Prompt+ works on the Vulkan engine (AMD, Intel) again.** In 1.0 it crashed the engine as soon as it
  started writing. The cause was a speed-up for writing that had only been measured on CUDA; the engine now
  uses it on CUDA only. On Vulkan Prompt+ writes 71–76 tokens per second (RTX 3090 on Vulkan), on CUDA
  113–115 as before. The engine updates once after this version.
- **MiniMax H3 Image: no more grid pattern.** Its images showed a fine 16-pixel grid. It came from Kokon
  decoding the image in tiles, which H3's decoder does not join cleanly; H3 is now always decoded in one
  piece (checked at 2048² and 3072² on 24 GB). The other models are unchanged.
- **MiniMax H3 Image and Vulkan:** H3 resets the graphics card on the Vulkan engine (also outside Kokon
  Modal), so the app now says so instead of crashing. On NVIDIA cards, use the CUDA engine.
- **Each engine starts from its own folder.** The Vulkan engine also loaded the CUDA engine's library when
  both were installed.
- **Engine options:** the app uses the engine's current option names (no more warnings in the engine log).
- **Setup:** while another engine is chosen but not installed or switched to yet, there is no Start button
  (it kept the current engine).
- **Tested on Windows (RTX 3090), CUDA and Vulkan:** Qwen-Image 2.1, Qwen-Image 2.1 Omni, FLUX.3 Klein,
  Fibo 2.0 Dev and Edit Turbo, Krea 2, MOSS-Image, Juggernaut MOSS and SenseNova U1.6: new images, Prompt+
  and edits (for the models that edit). CUDA and Vulkan give the same images.
- **Known issue:** with the Vulkan engine on an NVIDIA card, SenseNova U1.6 and sometimes Qwen-Image 2.1 Omni
  stop with "device lost" when started from Kokon Modal (the same engine run on its own did not). NVIDIA
  cards should use CUDA, Kokon Modal's default for them. Reports from AMD and Intel cards are welcome.
- **Mac:** the engine is built for macOS 15+ (Apple Silicon and Intel) and start-tested on GitHub's Intel
  Macs; a test on an Apple Silicon Mac is under way, reports are welcome. MiniMax H3 Image has not been run
  on a Mac (it needs about 48 GB of memory there).
- **MiniMax H3 Image licence (unchanged):** MiniMax's licence does not allow the model's use in the European
  Union, the United Kingdom, South Korea or the USA. Kokon Modal blocks nothing: read the
  [MiniMax H3 Image Community License](https://huggingface.co/MiniMaxAI/MiniMax-H3-Image/blob/main/LICENSE)
  and check whether you may use it where you are.
