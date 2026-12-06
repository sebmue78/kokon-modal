**Kokon Modal 1.0 update: Moss-Frame, Gemma 4 as an optional Prompt+ writer, better Prompt+ instructions for every model, and a switch for the AI watermark.**

- **New model: Moss-Frame 1.0** (JCMODEL, a fine-tune of MOSS-Image): fast new images in 4 steps, in photo,
  anime and painting styles, up to 1.5K; brushed changes and Expand. Its author publishes it only as a ComfyUI
  INT8 file, so Kokon downloads that (5.4 GB), converts it once into a file the engine runs better (a minute or
  two; about 7.6 GB of graphics memory instead of 13 to 19 GB, and no crash at 1536 px) and then deletes the
  download. Leftovers of an interrupted conversion are removed at the next start. It uses MOSS-Image's text
  encoder and decoder, so with MOSS-Image or Juggernaut Moss installed only the image model is new. About 4 s per
  image at 1024 px on an RTX 3090. Start your prompt with the look you want, or use Prompt+ (its own
  instructions, from the model card). Free to use, as its author confirmed.
- **The invisible AI watermark can be turned off** (Settings → General → Invisible AI watermark). It stays on by
  default: in the EU, the AI Act (Art. 50) requires images made with AI to be marked in a machine-readable way,
  and the watermark is part of how Kokon Modal does that. Turned off, new images still say in their file
  information that they were made with AI.
- **Gemma 4 can write your Prompt+ texts (optional).** Settings → General → Prompt+ → "Write with Gemma 4"
  downloads Gemma 4 12B (Apache 2.0) and llama.cpp's official server, about 8 GB. Gemma then writes Prompt+
  for every model and sees your images with every model, also with FLUX.3, Krea 2, MOSS-Image, Juggernaut Moss
  and SenseNova. In a test of 702 Prompt+ texts (every model and every kind of Prompt+, RTX 3090) it broke
  none of the instructions' rules, against 10 for the built-in writers, and was the only writer that read
  every painted area right. It needs about 11 GB of graphics memory while it writes (with less it also uses
  the computer's memory and is slower), adds 5 to 15 seconds to a Prompt+ image and stops before the image
  is made. Off by default; turned off again, "Delete" removes its files.
- **Prompt+ instructions rewritten from the makers' own guides.**
  - New images with Qwen-Image 2.1: written the way Qwen's own prompt writer for Qwen-Image 2.1 writes them
    (the whole frame with positions, the light, every text in reading order), 200–300 words.
  - Edits: the change is made fully, what stays is named but not described, people and products keep their
    look, a new picture of a subject (another place, a photo shoot) is built out completely, new text in the
    language the image already uses.
  - Combining images: people and animals from your images are pointed at, not described, so they stay alike.
  - FLUX.3 Klein: its own edit and combine instructions, from Black Forest Labs' editing guides.
  - Painted areas: Prompt+ names only what is inside the area (it removed a whole person when the area cut
    through her lap).
  - MiniMax H3 Image: new-image instructions from Mage.space's prompting guide for H3, and faces in sharp focus
    and evenly lit when people are in the picture, also with a film or vintage look (a test showed washed-out
    faces with a vintage look otherwise).
  - Detailed mode writes 300–450 words.
- **Fixed: areas with a text** (Edit → Areas). Remove and Change no longer blur the area, so the model can see
  what to remove; Prompt+ leaves each area's text as you wrote it instead of inventing an edit, and no longer
  fails with "Prompt+ could not write a prompt".
- **MiniMax H3 Image licence (unchanged):** MiniMax's licence does not allow the model's use in the European
  Union, the United Kingdom, South Korea or the USA. Kokon Modal blocks nothing: read the
  [MiniMax H3 Image Community License](https://huggingface.co/MiniMaxAI/MiniMax-H3-Image/blob/main/LICENSE)
  and check whether you may use it where you are.
