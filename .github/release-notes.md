**Kokon Modal 1.0 update: Layer+, Fix faces and Ideogram 4.6.**

- **Layer+ in the Layers lab.** A new "Layer+" button next to "Split into layers": the AI splits the photo into
  transparent layers and fills in what each layer hides, whole objects and a background without holes. It runs
  Ming-Image-0.2-Design-Layer by inclusionAI (MIT), downloaded the first time (about 19 GB).
  - Which layers: the objects picked in the lab become the layers (in the order of the list), plus the
    background. With nothing picked, describe the layers in words, front to back ("Layer 1: The tree
    Layer 2: The lake Layer 3: The cottage", or one per line; a background layer is added), or let it choose
    2 to 8 layers itself.
  - Where a layer shows in your photo it keeps your photo's pixels; only what was hidden is drawn by the AI.
  - "Fine detail" draws at about 1 MP instead of 0.25 MP: cleaner edges and fill, about four times slower.
  - A progress bar shows loading the model, the steps with the time left, decoding and saving.
  - The layers open in the layer editor like a normal split, each also as an image in the gallery.
  - Its 12 GB text encoder is a GGUF made for Kokon Modal from the BF16 original (mean difference under 0.6/255
    on test images): [sebmue/Ming-Image-0.2-Design-Layer-GGUF](https://huggingface.co/sebmue/Ming-Image-0.2-Design-Layer-GGUF).
    The engine support (the layer model's frame axis, its Qwen2.5-VL vision tower) is Kokon Modal's own port.
  - Tested on an RTX 3090 (Windows 11): about 36 s for the steps at 0.25 MP.

- **Fix faces.** Small faces get a second, close-up pass after an image is made, like ADetailer: a small face
  detector (YOLOv8s, 45 MB, downloaded once) finds faces the model drew under 240 px, and each is redrawn at a
  larger size with the same prompt and blended back with a soft oval edge (up to 8 faces). In edits, faces that
  the edit did not change (kept from your original) are skipped. On by default; Settings → General → Fix faces.

- **New model: Ideogram 4.6 dev.** Ideogram's open image model, strong at text, posters, logos and signs: new
  images, edits of a whole photo and combining images, 12 steps without CFG. Brushed changes and Expand are
  plain inpainting. About 25 s for a 1 MP image or edit on an RTX 3090; in Kokon Modal's tests a poster's text
  came out spelled right and an edit kept the rest of the scene. A 5.8 GB download (leejet's Q4_K_M GGUF); it
  shares the text encoder with Qwen-Image 2.1 and the decoder with FLUX.3. Licence: Ideogram 4.6
  Non-Commercial License, free for non-commercial use; commercial use only under 1 million USD yearly revenue.
  The app shows the terms before the download. Model tips list it for every job.

- **New engine** (stable-diffusion.cpp, Kokon Modal's build): Ideogram 4.6 support (upstream #2565) and the
  Ming-Image layer model. Download it in the app when it asks.
