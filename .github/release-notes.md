- **New model: SenseNova U1.6** (SenseNova, 8B MoT, Apache-2.0: commercial use allowed). Choose it in the
  model menu at the top; it downloads the first time.
  - Stylish portraits, posters and illustrations from text at about 4 MP (2048×2048), drawn directly in
    pixels. One file holds the whole model: no text encoder or decoder of its own.
  - Fast: Kokon merges SenseNova's 8-step LoRA into the model after the download (once, about a
    minute), so it runs 8 steps without CFG: about 30 s at 2048×2048 on an RTX 3090. The engine does not
    apply LoRAs to this model, so LoRAs of your own don't work with it yet.
  - One 8-bit file (20.7 GB) on every card: it fits a 24 GB card; smaller cards keep part of it in
    system memory. The merge briefly needs another 20.7 GB free on the drive.
  - Text to image only: Kokon's engine runs no edits for it, so edits, brushed changes and Expand are
    not offered.
  - Prompt+ has its own instructions, written from SenseNova's prompt guide: one paragraph that settles
    style, composition, light and texture, with visible text in quotes. Another installed model
    (Qwen-Image 2.1 first) writes the prompt, which adds a model load.
- **Fix: the engine no longer fails to start when the second GPU set in Settings isn't there.** On a
  computer with one graphics card, a second GPU saved earlier (for example "cuda2" from a computer with
  more cards) stopped sd-server with "backend 'cuda2' was not found", for every model. Settings hides
  the second GPU choice when there is only one card, so it could not be turned off there. Kokon now
  checks the engine's list of cards before it starts and leaves out a second GPU that isn't on the
  list. The setting itself is kept, so it works again once that card is back.
