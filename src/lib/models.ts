// Fork: the models of Kokon Modal's catalog besides Qwen-Image 2.1, by profile id (which is also
// the model id). One place for their names and what they do: the model menu, Settings → Models,
// Settings → LoRA and Setup read it. qls-core's `EXTRA_CATALOG_PROFILES` lists the same ids.

const TEXT_ONLY =
  "Text to image, plus brushed changes and Expand as plain inpainting. Whole-photo edits and combining images need Qwen-Image 2.1, FLUX.3 or Fibo 2.0.";

export interface CatalogModel {
  /** Short name for menus ("FLUX.3 Klein"). */
  name: string;
  /** Full name ("FLUX.3 Image Klein"). */
  full: string;
  /** One line on what it does (the model menu's tooltip). */
  hint: string;
  /** What it is, for Settings → Models. */
  about: string;
  /** Fork: terms to read before the download (licence limits, untested), shown before every download of it. */
  notice?: string;
}

export const CATALOG_MODELS: Record<string, CatalogModel> = {
  // Keyed by profile id like the others; its model is Qwen-Image 2.1, so Qwen's LoRAs and edits apply.
  "qwen-image-2.1-turbo-f16": {
    name: "Qwen-Image 2.1 · 16-bit",
    full: "Qwen-Image 2.1 Turbo, full precision (16-bit)",
    hint: "Qwen-Image 2.1 without 4-bit quantization: finest detail, needs a 16 GB+ card",
    about:
      "The same Qwen-Image 2.1 Turbo in full 16-bit precision (14.2 GB) with the 8-bit text encoder, instead of the 4-bit files: no quantization loss, a little finer detail and text. Best on a card with 16 GB or more; on smaller cards parts of it are moved to system memory and it is slower. Everything Qwen-Image 2.1 does works the same, with the same LoRAs. Qwen Research License: research and evaluation, non-commercial.",
  },
  // Its own model id: its Turbo LoRA (set up with it) is not offered for Qwen-Image 2.1 Turbo.
  "qwen-image-2.1-omni": {
    name: "Qwen-Image 2.1 Omni",
    full: "Qwen-Image 2.1 Uncensored Omni",
    hint: "Qwen-Image 2.1 without content filter: new images and edits, 8 steps with its Turbo LoRA (non-commercial license)",
    about:
      "chatrlabs' uncensored version of the full Qwen-Image 2.1: new images, edits of a whole photo, combining images and brushed changes, like Qwen-Image 2.1 Turbo. Its Turbo LoRA is downloaded with it and switched on (8 steps without CFG); turned off, the model runs 35 steps at CFG 5, about 6x slower. On a Mac, Kokon's Mac engine runs it with its Turbo LoRA; without the LoRA (CFG 5) the standard engine does. Qwen Research License: research and evaluation, non-commercial.",
  },
  "flux-3-image-klein": {
    name: "FLUX.3 Klein",
    full: "FLUX.3 Image Klein",
    hint: "New images, edits of a whole photo and combining images (non-commercial license)",
    about:
      "Black Forest Labs' 5.6B model, 16 steps: new images, edits of a whole photo and combining up to 10 images; brushed changes are plain inpainting. Turn on Prompt+ for best results. FLUX Kommunity License: non-commercial use, commercial outputs only for qualifying users.",
  },
  // Ideogram's model: text and posters, edits with references; non-commercial licence (notice).
  "ideogram-4.6-dev": {
    name: "Ideogram 4.6",
    full: "Ideogram 4.6 dev",
    hint: "Text and posters: new images, edits of a whole photo and combining images (non-commercial license)",
    about:
      "Ideogram's open image model, strong at text, posters and logos, 12 steps without CFG (about 25 s at 1 MP on an RTX 3090): new images, edits of a whole photo and combining images; brushed changes and Expand are plain inpainting. A 5.8 GB download; it shares the text encoder with Qwen-Image 2.1 and the decoder with FLUX.3. Ideogram 4.6 Non-Commercial License.",
    notice:
      "Ideogram 4.6 Non-Commercial License: free for non-commercial use; commercial use only for people and companies under 1 million USD yearly revenue, and where the law asks for it, AI-made images must be labelled. Read the terms (huggingface.co/ideogram-ai/Ideogram-4.6-dev) before you use it.",
  },
  "fibo-2.0-dev": {
    name: "Fibo 2.0 Dev",
    full: "Fibo 2.0 Dev",
    hint: "New images, edits of a whole photo and combining images (non-commercial license)",
    about:
      "Bria's 8B model, 20 steps with CFG: new images, edits of a whole photo and combining up to 10 images (refer to them as <image_1>, <image_2>); brushed changes are plain inpainting. Prompt+ sees your images. CC BY-NC 4.0: non-commercial use only.",
  },
  "fibo-2.0-edit-turbo": {
    name: "Fibo 2.0 Edit Turbo",
    full: "Fibo 2.0 Edit Turbo",
    hint: "Fast edits of a photo and combining images, 4 steps; no new images from text (non-commercial license)",
    about:
      "Bria's 8B model distilled for editing, 4 steps: edits of a whole photo and combining up to 10 images, much faster than Dev. It needs a photo: for new images from text, use Fibo 2.0 Dev or another model. CC BY-NC 4.0: non-commercial use only.",
  },
  "krea-2-turbo": {
    name: "Krea 2 Turbo",
    full: "Krea 2 Turbo",
    hint: "New images from text, brushed changes and Expand",
    about: `Krea's 12.9B model, 8 steps, up to 2K (Krea 2 Community License). ${TEXT_ONLY}`,
  },
  "moss-image-sft": {
    name: "MOSS-Image",
    full: "MOSS-Image SFT",
    hint: "New images from text (with negative prompts), brushed changes and Expand",
    about: `OpenMOSS's 5B model, 20 steps with CFG, negative prompts work (Apache-2.0). ${TEXT_ONLY}`,
  },
  // Its own model id: its LoRAs and Prompt+ instructions are not MOSS-Image SFT's.
  "juggernaut-moss-turbo": {
    name: "Juggernaut Moss",
    full: "Juggernaut Moss Turbo",
    hint: "Photographic new images from text in 6 steps, brushed changes and Expand",
    about: `KandooAI's fine-tune of MOSS-Image for photography and film stills, with his Turbo built in: 6 steps without CFG, about 2 MP (Apache-2.0, commercial use allowed). Shares MOSS-Image's text encoder, so with MOSS-Image installed only the image model is new. Prompt+ follows KandooAI's prompting guide for it; another installed model (Qwen-Image 2.1 first) writes the prompt, which adds a model load. ${TEXT_ONLY}`,
  },
  // Its own model id: its LoRAs and Prompt+ instructions are not MOSS-Image SFT's.
  "moss-frame": {
    name: "Moss-Frame",
    full: "Moss-Frame 1.0",
    hint: "New images in 4 steps: photos, anime and painting styles; brushed changes and Expand",
    about: `JCMODEL's fine-tune of MOSS-Image for photography, anime and painted styles, 4 steps without CFG, up to 1.5K (free to use, as its author confirmed). It comes as a 5.4 GB file that Kokon converts once after the download (a minute or two) and then deletes. Shares MOSS-Image's text encoder, so with MOSS-Image or Juggernaut Moss installed only the image model is new. Start the prompt with the look you want ("An unretouched photograph…", "Anime-style illustration, flat 2D animation look…"), or turn on Prompt+: another installed model (Qwen-Image 2.1 first) writes it, which adds a model load. ${TEXT_ONLY}`,
  },
  // Its own model id: one file holds the whole model (no text encoder or VAE of its own).
  "sensenova-u1.6": {
    name: "SenseNova U1.6",
    full: "SenseNova U1.6 8B MoT",
    hint: "Stylish portraits, posters and illustrations at about 4 MP; slow (text to image only)",
    about:
      "SenseNova's 8B model that draws directly in pixels, made for stylish portraits, posters and illustrations at about 4 MP (2048×2048). It runs its full 50 steps with CFG, so it is slow: about 2 minutes per image at Fast and 3.5 minutes at Best on an RTX 3090. One file holds the whole model (12 to 21 GB, chosen for your card). LoRAs don't apply to it yet. Describe the style, composition, light and texture, or turn on Prompt+: another installed model (Qwen-Image 2.1 first) writes the prompt, which adds a model load. Text to image only: no edits, brushed changes or Expand yet. Apache-2.0, commercial use allowed.",
  },
  // MiniMax's image model: 6 steps without CFG; its licence excludes some countries (notice).
  "minimax-h3-image": {
    name: "MiniMax H3 Image",
    full: "MiniMax H3 Image (experimental)",
    hint: "Experimental: large, detailed new images at 4 MP and more (text to image only; licence excludes the EU, UK, South Korea and USA)",
    about:
      "MiniMax's image model, distilled to 6 steps without CFG. It works best with large images, so its presets start at 4 MP (2048×2048) and go to 9 MP. Large download: the image model (9 to 22 GB, chosen for your card), an 18.2 GB text encoder (Qwen3-VL 32B, kept in system memory) and a 1.2 GB decoder. Write a detailed English description of the whole picture, or turn on Prompt+: another installed model (Qwen-Image 2.1 first) writes it in MiniMax's style, which adds a model load. Text to image only for now.",
    notice:
      "Experimental and untested: the Kokon Modal team has not run this model, because MiniMax's licence does not allow its use in the European Union, the United Kingdom, South Korea or the USA. Kokon Modal blocks nothing: check the MiniMax H3 Image Community License (huggingface.co/MiniMaxAI/MiniMax-H3-Image) and whether you may use it where you are. Known issue: it does not run on the Vulkan engine yet.",
  },
};

/** Fork: the question before a catalog model's download, with its notice when it has one. */
export function downloadQuestion(id: string, name: string): string {
  const notice = CATALOG_MODELS[id]?.notice;
  const ask = `${name} is not downloaded yet. Download it now? Kokon Modal switches to it when the download is done.`;
  return notice ? `${notice}\n\n${ask}` : ask;
}

/** The catalog ids, e.g. for the "<id>:<preset>" label of a running download. */
export const CATALOG_IDS = Object.keys(CATALOG_MODELS);

/** Short name and what a model does. */
export function modelLabel(p: { id?: string; model: string; source: string }): { name: string; hint: string } {
  // Fork: by profile id first (the 16-bit Qwen is the Qwen model with files of its own).
  const m = (p.id ? CATALOG_MODELS[p.id] : undefined) ?? CATALOG_MODELS[p.model];
  if (m) return { name: m.name, hint: m.hint };
  return { name: p.source === "user" ? "Qwen-Image 2.1 (your files)" : "Qwen-Image 2.1", hint: "Everything: new images, edits of a whole photo and combining images" };
}
