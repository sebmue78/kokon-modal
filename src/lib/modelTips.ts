// Fork: which model to pick for what. The hover cards on the composer's buttons and the "Which model?"
// overlay (components/ModelTips.tsx) read this. Every claim carries where it comes from: Kokon Modal's
// own tests (RTX 3090, Windows 11), the maker's model card or report, or early user reports (Reddit,
// published reviews). What each model can do follows qls-core's `ProfileCapabilities` per profile;
// modelTips.test.ts keeps every model in every task, either as a pick or as "can't".
//
// Research: 2026-12-06/07. Sources are listed in `SOURCES` and shown at the bottom of the overlay.

import { CATALOG_MODELS } from "./models";

export type TipTask = "new" | "edit" | "combine" | "paint" | "expand";

export const TIP_TASKS: TipTask[] = ["new", "edit", "combine", "paint", "expand"];

/** Profile id of the default model (qls-core `OFFICIAL_PROFILE_ID`). */
export const QWEN = "qwen-image-2.1";

/** Every model Kokon Modal offers, by profile id, in menu order. */
export const TIP_MODELS = [
  QWEN,
  "qwen-image-2.1-turbo-f16",
  "qwen-image-2.1-omni",
  "flux-3-image-klein",
  "ideogram-4.6-dev",
  "fibo-2.0-dev",
  "fibo-2.0-edit-turbo",
  "krea-2-turbo",
  "moss-image-sft",
  "juggernaut-moss-turbo",
  "moss-frame",
  "sensenova-u1.6",
  "minimax-h3-image",
] as const;

export type Source = "kokon" | "maker" | "users";

export interface Pick {
  id: string;
  /** What it is the pick for, two to four words ("All-rounder", "Fastest"). */
  tag: string;
  /** Strengths for this task, one or two short sentences. */
  good: string;
  /** Weaknesses for this task. */
  watch: string;
  /** Where the strengths and weaknesses come from. */
  from: Source[];
}

export interface TaskGuide {
  /** The button the card belongs to. */
  label: string;
  title: string;
  /** One line under the title. */
  lead: string;
  /** Best first; the hover card shows the first three. */
  picks: Pick[];
  /** Models that cannot do it in Kokon Modal, and what to use instead. */
  cannot: string[];
  cannotNote: string;
  /** A practical hint for this task, independent of the model. */
  hint?: string;
}

export interface ModelFacts {
  /** Speed in Kokon Modal, in words, measured where a number is given. */
  speed: string;
  /** Download on a 24 GB card. */
  download: string;
  licence: string;
  /** Free for commercial use of the model (not legal advice: read the licence). */
  commercial: "yes" | "no" | "limits";
}

export const MODEL_FACTS: Record<string, ModelFacts> = {
  [QWEN]: { speed: "Fast (8 steps)", download: "About 12 GB", licence: "Qwen Research License", commercial: "no" },
  "qwen-image-2.1-turbo-f16": { speed: "Fast on 16 GB+ cards, slower below", download: "14.2 GB model plus its 8-bit text encoder", licence: "Qwen Research License", commercial: "no" },
  "qwen-image-2.1-omni": { speed: "Fast with its Turbo LoRA (8 steps); 35 steps without it", download: "About 8.4 GB after Qwen-Image 2.1", licence: "Qwen Research License", commercial: "no" },
  "flux-3-image-klein": { speed: "Medium (16 steps)", download: "About 12 GB", licence: "FLUX Kommunity License", commercial: "no" },
  "ideogram-4.6-dev": { speed: "Fast: about 25 s at 1 MP on an RTX 3090 (12 steps)", download: "5.8 GB after Qwen-Image 2.1 and FLUX.3", licence: "Ideogram 4.6 Non-Commercial License", commercial: "limits" },
  "fibo-2.0-dev": { speed: "Slow (20 steps with CFG)", download: "About 16 GB (about 10 GB after FLUX.3)", licence: "CC BY-NC 4.0", commercial: "no" },
  "fibo-2.0-edit-turbo": { speed: "Fast (4 steps)", download: "About 16 GB (about 10 GB after FLUX.3)", licence: "CC BY-NC 4.0", commercial: "no" },
  "krea-2-turbo": { speed: "Fast (8 steps)", download: "About 18 GB", licence: "Krea 2 Community License", commercial: "limits" },
  "moss-image-sft": { speed: "Slow (20 steps with CFG)", download: "About 12 GB", licence: "Apache-2.0", commercial: "yes" },
  "juggernaut-moss-turbo": { speed: "Fast (6 steps), at 1.5 MP and more", download: "5.7 GB after MOSS-Image", licence: "Apache-2.0", commercial: "yes" },
  "moss-frame": { speed: "Fastest: about 4 s at 1024 px on an RTX 3090", download: "5.4 GB after MOSS-Image", licence: "Free to use, as its author confirmed", commercial: "yes" },
  "sensenova-u1.6": { speed: "Slow: 2 to 3.5 minutes per image on an RTX 3090", download: "About 21 GB", licence: "Apache-2.0", commercial: "yes" },
  "minimax-h3-image": {
    speed: "About 20 s at 2048 px, 45 s at 3072 px on an RTX 3090",
    download: "About 33 GB",
    licence: "MiniMax H3 Image Community License: not for use in the EU, the UK, South Korea or the USA",
    commercial: "limits",
  },
};

const MOSS_FAMILY_PROMPT = "Prompt+ for it is written by another installed model (an extra model load), unless Gemma 4 writes Prompt+.";

export const TASK_GUIDES: Record<TipTask, TaskGuide> = {
  new: {
    label: "New image",
    title: "Which model for a new image?",
    lead: "Every model here makes new images from text. They differ most in look, speed and how much text they get right.",
    picks: [
      {
        id: QWEN,
        tag: "All-rounder",
        good: "Follows detailed prompts well, gets short text right, and can make transparent backgrounds. Fast at 8 steps, and it can edit the result afterwards.",
        watch: "Photos can look a little smooth, grainy or yellowish. 2K images take much longer than 1K. Research licence: not for commercial use.",
        from: ["kokon", "users"],
      },
      {
        id: "krea-2-turbo",
        tag: "Best looks",
        good: "The most aesthetic of the fast models: strong photographic and artistic looks, film grain, motion blur and mood, up to 2K. Long, detailed prompts work best.",
        watch: "Big titles come out right, but long or small text is less reliable. No edits of a whole photo, and the largest download of the fast models.",
        from: ["maker", "users"],
      },
      {
        id: "flux-3-image-klein",
        tag: "Posters and drafts",
        good: "In its maker's tests the best open model for new images; posters and their text come out well, and it is quick for drafts.",
        watch: "Early users report wrong hands and bodies and other artifacts. Non-commercial licence.",
        from: ["maker", "users"],
      },
      {
        id: "ideogram-4.6-dev",
        tag: "Text and posters",
        good: "Ideogram's model: posters, logos and signs with text spelled right, also longer lines. Fast at 12 steps; it can edit the result afterwards.",
        watch: "Not for transparent backgrounds. Non-commercial licence (commercial use only under 1 million USD yearly revenue).",
        from: ["kokon", "maker"],
      },
      {
        id: "minimax-h3-image",
        tag: "Most detail",
        good: "Large, very detailed images of 4 to 9 MP that follow long prompts closely. Fast for its size.",
        watch: "Needs a detailed prompt: turn on Prompt+, or faces can come out flat (Kokon's test with a vintage film look). Experimental, about 33 GB, not on the Vulkan engine, and its licence excludes the EU, the UK, South Korea and the USA.",
        from: ["kokon", "maker"],
      },
      {
        id: "sensenova-u1.6",
        tag: "Stylish portraits",
        good: "Portraits, posters and illustrations with a camera-like look (motion blur, film grain) at about 4 MP. Commercial use allowed.",
        watch: "Slow: 2 to 3.5 minutes per image on an RTX 3090. Text to image only.",
        from: ["kokon", "maker"],
      },
      {
        id: "juggernaut-moss-turbo",
        tag: "Photos and film stills",
        good: "Photographic images and film stills at about 2 MP in 6 steps; in its author's test it beat MOSS-Image in 73% of comparisons. Commercial use allowed.",
        watch: "Always at 1.5 MP or more (its author advises against 1 MP), so not the quickest. " + MOSS_FAMILY_PROMPT,
        from: ["maker", "kokon"],
      },
      {
        id: "moss-frame",
        tag: "Fastest",
        good: "About 4 s per image at 1024 px. Photos, anime, painting and ink styles; start the prompt with the look you want.",
        watch: "Text in the image is often misspelled at its 4 steps (Kokon's test). Up to 1.5K. " + MOSS_FAMILY_PROMPT,
        from: ["kokon", "maker"],
      },
      {
        id: "moss-image-sft",
        tag: "Long text and layouts",
        good: "The best open model for long text in images (signs, notes, paragraphs) and for placing things exactly. Takes negative prompts. Commercial use allowed.",
        watch: "Looks less polished than the others, and hands can go wrong. Slow at 20 steps. " + MOSS_FAMILY_PROMPT,
        from: ["maker", "users"],
      },
      {
        id: "fibo-2.0-dev",
        tag: "Licensed data",
        good: "Trained only on licensed images; strong prompt control (Prompt+ writes the structured caption it was trained on). On par with Qwen-Image 2.1 in public rankings.",
        watch: "Slow at 20 steps with CFG, about 1 MP. Non-commercial licence.",
        from: ["maker", "users"],
      },
      {
        id: "qwen-image-2.1-turbo-f16",
        tag: "Finest Qwen detail",
        good: "Qwen-Image 2.1 without 4-bit quantization: a little finer detail and text.",
        watch: "Needs a 16 GB card or more to stay fast. Research licence.",
        from: ["kokon"],
      },
      {
        id: "qwen-image-2.1-omni",
        tag: "No content filter",
        good: "The full Qwen-Image 2.1 without its content filter, fast with its Turbo LoRA.",
        watch: "Without its Turbo LoRA it needs 35 steps. Research licence.",
        from: ["kokon"],
      },
    ],
    cannot: ["fibo-2.0-edit-turbo"],
    cannotNote: "Fibo 2.0 Edit Turbo only edits: use Fibo 2.0 Dev for new images.",
    hint: "Not sure? Make the same prompt with two models and compare: the look differs more between models than between seeds.",
  },
  edit: {
    label: "Edit image",
    title: "Which model to edit a photo with a prompt?",
    lead: "Edits change the whole photo from your words: a new background, another season, a different outfit, new text.",
    picks: [
      {
        id: QWEN,
        tag: "All-rounder",
        good: "Keeps people, pose and products while it changes what you ask; changes text in the image; can cut a subject out onto a transparent background.",
        watch: "Small details can shift with each edit, so check faces and fine text. Research licence.",
        from: ["kokon", "maker", "users"],
      },
      {
        id: "fibo-2.0-edit-turbo",
        tag: "Fast and faithful",
        good: "4 steps. Built to keep identity, layout and light outside the change; its maker reports Fibo 2.0 as the best open model for edits.",
        watch: "About 1 MP. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "flux-3-image-klein",
        tag: "Bold changes",
        good: "Strong at big changes: a new style, a new setting, a poster from a photo.",
        watch: "Changes more of the photo than asked: in one review only 38% of the picture stayed the same after one object was swapped. Not for faces, logos or products that must stay exact.",
        from: ["users"],
      },
      {
        id: "ideogram-4.6-dev",
        tag: "Text in photos",
        good: "Changes a photo and keeps the rest of the scene as it was; good at adding or replacing text and signs. Fast at 12 steps.",
        watch: "Prompt+ edits from your words alone (it does not see the photo). Non-commercial licence (commercial use only under 1 million USD revenue).",
        from: ["kokon", "maker"],
      },
      {
        id: "fibo-2.0-dev",
        tag: "Full-quality Fibo",
        good: "The same faithful edits as Edit Turbo, from the full model.",
        watch: "Slow at 20 steps with CFG. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "qwen-image-2.1-turbo-f16",
        tag: "Finest Qwen detail",
        good: "Qwen's edits with a little finer detail and text.",
        watch: "Needs a 16 GB card or more to stay fast.",
        from: ["kokon"],
      },
      {
        id: "qwen-image-2.1-omni",
        tag: "No content filter",
        good: "Qwen's edits without its content filter.",
        watch: "35 steps without its Turbo LoRA.",
        from: ["kokon"],
      },
    ],
    cannot: ["krea-2-turbo", "moss-image-sft", "juggernaut-moss-turbo", "moss-frame", "sensenova-u1.6", "minimax-h3-image"],
    cannotNote: "These make new images only. Krea 2 and the MOSS models can still change a painted area (Paint area) or Expand.",
    hint: "One change per edit works best. For a small thing, paint it instead: the rest of the photo then stays exactly as it is.",
  },
  combine: {
    label: "Add images",
    title: "Which model to combine images?",
    lead: "Put a person, a product or a style from your images into a new picture. Call them image 1, image 2… in the prompt.",
    picks: [
      {
        id: QWEN,
        tag: "People and products",
        good: "Up to 10 images; keeps faces and products recognizable. Users turned a phone snapshot plus references into a product shot.",
        watch: "With many images the result depends on their order and size: put the most important one first. Research licence.",
        from: ["maker", "users"],
      },
      {
        id: "flux-3-image-klein",
        tag: "Strong compositions",
        good: "Up to 10 images; its maker ranks it first among open models for combining images.",
        watch: "Faces and products can drift from the originals. Non-commercial licence.",
        from: ["maker", "users"],
      },
      {
        id: "ideogram-4.6-dev",
        tag: "Posters from images",
        good: "Takes several images as references, so products or people can go into a poster with its text.",
        watch: "Not tested by Kokon's team with several images yet. Non-commercial licence (commercial use only under 1 million USD revenue).",
        from: ["maker"],
      },
      {
        id: "fibo-2.0-edit-turbo",
        tag: "Fast",
        good: "Combines images in 4 steps.",
        watch: "About 1 MP, not tested by Kokon Modal's team on many references. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "fibo-2.0-dev",
        tag: "Full-quality Fibo",
        good: "The same with the full model.",
        watch: "Slow at 20 steps with CFG. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "qwen-image-2.1-turbo-f16",
        tag: "Finest Qwen detail",
        good: "Qwen's combining with a little finer detail.",
        watch: "Needs a 16 GB card or more to stay fast.",
        from: ["kokon"],
      },
      {
        id: "qwen-image-2.1-omni",
        tag: "No content filter",
        good: "Qwen's combining without its content filter.",
        watch: "35 steps without its Turbo LoRA.",
        from: ["kokon"],
      },
    ],
    cannot: ["krea-2-turbo", "moss-image-sft", "juggernaut-moss-turbo", "moss-frame", "sensenova-u1.6", "minimax-h3-image"],
    cannotNote: "These take no reference images in Kokon Modal: describe the person or thing in words instead.",
    hint: "Say what to take from each image: “the woman from image 1, the jacket from image 2”.",
  },
  paint: {
    label: "Paint area",
    title: "Which model to change a painted area?",
    lead: "Only the painted area changes; the rest stays as it is. Remove, Replace, Add, Change, and Areas with a text each.",
    picks: [
      {
        id: QWEN,
        tag: "Best fit",
        good: "Sees the whole photo, so what it paints matches its light, perspective and style. Removes things cleanly, and reads the text of each area.",
        watch: "Research licence.",
        from: ["kokon"],
      },
      {
        id: "flux-3-image-klein",
        tag: "Sees the photo",
        good: "Also sees the whole photo while it paints; good for bold new objects.",
        watch: "Early users report wrong hands and bodies at times. Non-commercial licence.",
        from: ["kokon", "users"],
      },
      {
        id: "ideogram-4.6-dev",
        tag: "Text in an area",
        good: "Repaints the painted area, for example new lettering on a sign.",
        watch: "Plain inpainting, not tested by Kokon's team yet. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "fibo-2.0-edit-turbo",
        tag: "Fast",
        good: "Sees the whole photo, 4 steps, keeps the rest faithfully.",
        watch: "About 1 MP. Non-commercial licence.",
        from: ["maker", "kokon"],
      },
      {
        id: "krea-2-turbo",
        tag: "Best looks",
        good: "Plain inpainting: paints the area from your words in Krea's look and blends it with what is around it.",
        watch: "It does not read an instruction: describe what the area should show (“a red armchair”), not the change (“make the chair red”). Remove fills the area with background that matches its surroundings.",
        from: ["kokon"],
      },
      {
        id: "juggernaut-moss-turbo",
        tag: "Photos",
        good: "Plain inpainting with Juggernaut's photographic look. Commercial use allowed.",
        watch: "Describe what the area should show, not the change. Paints at 1.5 MP or more.",
        from: ["kokon"],
      },
      {
        id: "moss-frame",
        tag: "Fastest",
        good: "Plain inpainting in seconds, in photo, anime or painting style.",
        watch: "Describe what the area should show. Text inside the area is often misspelled.",
        from: ["kokon"],
      },
      {
        id: "moss-image-sft",
        tag: "Text in an area",
        good: "Plain inpainting; the best of these for a sign or a note with text.",
        watch: "Describe what the area should show. Slow at 20 steps.",
        from: ["kokon", "maker"],
      },
      {
        id: "fibo-2.0-dev",
        tag: "Full-quality Fibo",
        good: "Sees the whole photo, from the full model.",
        watch: "Slow at 20 steps with CFG. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "qwen-image-2.1-turbo-f16",
        tag: "Finest Qwen detail",
        good: "Qwen's painted changes with a little finer detail.",
        watch: "Needs a 16 GB card or more to stay fast.",
        from: ["kokon"],
      },
      {
        id: "qwen-image-2.1-omni",
        tag: "No content filter",
        good: "Qwen's painted changes without its content filter.",
        watch: "35 steps without its Turbo LoRA.",
        from: ["kokon"],
      },
    ],
    cannot: ["sensenova-u1.6", "minimax-h3-image"],
    cannotNote: "SenseNova U1.6 and MiniMax H3 Image make new images only in Kokon Modal.",
    hint: "Paint a little beyond the edges of the thing, and include its shadow.",
  },
  expand: {
    label: "Expand",
    title: "Which model to expand a photo?",
    lead: "The model draws what lies beyond the borders: more sky, more room, a wider frame.",
    picks: [
      {
        id: QWEN,
        tag: "Most consistent",
        good: "Sees the whole photo, so the new borders continue its scene, light and style.",
        watch: "Research licence.",
        from: ["kokon"],
      },
      {
        id: "flux-3-image-klein",
        tag: "Sees the photo",
        good: "Also continues the scene from the whole photo.",
        watch: "Non-commercial licence.",
        from: ["kokon"],
      },
      {
        id: "ideogram-4.6-dev",
        tag: "Ideogram",
        good: "Fills the new border with Ideogram's look, fast at 12 steps.",
        watch: "Plain inpainting, not tested by Kokon's team yet. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "krea-2-turbo",
        tag: "Best looks",
        good: "Plain outpainting with Krea's look, up to 2K.",
        watch: "Describe the whole scene, not the change: it reads no instruction.",
        from: ["kokon"],
      },
      {
        id: "juggernaut-moss-turbo",
        tag: "Photos",
        good: "Plain outpainting with a photographic look. Commercial use allowed.",
        watch: "Describe the whole scene. Works at 1.5 MP or more.",
        from: ["kokon"],
      },
      {
        id: "moss-frame",
        tag: "Fastest",
        good: "Plain outpainting in seconds.",
        watch: "Describe the whole scene. Up to 1.5K.",
        from: ["kokon"],
      },
      {
        id: "fibo-2.0-edit-turbo",
        tag: "Fast",
        good: "Sees the whole photo, 4 steps.",
        watch: "About 1 MP. Non-commercial licence.",
        from: ["maker", "kokon"],
      },
      {
        id: "fibo-2.0-dev",
        tag: "Full-quality Fibo",
        good: "Sees the whole photo, from the full model.",
        watch: "Slow at 20 steps with CFG. Non-commercial licence.",
        from: ["maker"],
      },
      {
        id: "moss-image-sft",
        tag: "Commercial use",
        good: "Plain outpainting. Commercial use allowed.",
        watch: "Describe the whole scene. Slow at 20 steps.",
        from: ["kokon"],
      },
      {
        id: "qwen-image-2.1-turbo-f16",
        tag: "Finest Qwen detail",
        good: "Qwen's expanding with a little finer detail.",
        watch: "Needs a 16 GB card or more to stay fast.",
        from: ["kokon"],
      },
      {
        id: "qwen-image-2.1-omni",
        tag: "No content filter",
        good: "Qwen's expanding without its content filter.",
        watch: "35 steps without its Turbo LoRA.",
        from: ["kokon"],
      },
    ],
    cannot: ["sensenova-u1.6", "minimax-h3-image"],
    cannotNote: "SenseNova U1.6 and MiniMax H3 Image make new images only in Kokon Modal.",
    hint: "Expand a little at a time: a wide jump on one side gives the model more to invent.",
  },
};

export const SOURCE_LABEL: Record<Source, string> = {
  kokon: "Kokon Modal's tests",
  maker: "the maker",
  users: "user reports",
};

/** Where the overlay's claims come from. */
export const SOURCES: { label: string; url: string }[] = [
  { label: "Qwen-Image 2.1 (Qwen blog)", url: "https://alibabacloud.com/blog/qwen-image-2-1-compact-efficient-and-unified-image-creation_603586" },
  { label: "Qwen-Image 2.1: early tests and user reports (AIREITER)", url: "https://aireiter.com/blog/qwen-image-2-1-review-tested-local-vram-license" },
  { label: "Qwen-Image 2.1: Reddit reports (AirMore)", url: "https://airmore.ai/ai-review/qwen-image-2-1-review" },
  { label: "Ideogram 4.6 dev (Ideogram)", url: "https://huggingface.co/ideogram-ai/Ideogram-4.6-dev" },
  { label: "FLUX.3 Image Klein in ComfyUI (Comfy)", url: "https://blog.comfy.org/p/flux-3-image-klein-in-comfyui-56b" },
  { label: "FLUX.3 Image Klein: typography and editing tests (AIREITER)", url: "https://aireiter.com/blog/flux-3-image-klein-review-tested" },
  { label: "Krea 2 technical report (Krea)", url: "https://krea.ai/blog/krea-2-technical-report" },
  { label: "Krea 2 review (Kittl)", url: "https://www.kittl.com/blogs/kittl-review-krea-2/" },
  { label: "Fibo 2.0 review (BuildFastWithAI)", url: "https://www.buildfastwithai.com/blogs/fibo-2-0-review" },
  { label: "MOSS-Image (OpenMOSS)", url: "https://raw.githubusercontent.com/OpenMOSS/MOSS-Image/master/README.md" },
  { label: "Juggernaut Moss (KandooAI)", url: "https://civitai.com/models/3042282" },
  { label: "Moss-Frame (JCMODEL)", url: "https://huggingface.co/JCMODEL/Moss-Frame" },
  { label: "SenseNova U1.6 in ComfyUI (Comfy)", url: "https://docs.comfy.org/tutorials/image/sensenova/sensenova-u1-6" },
  { label: "MiniMax H3 Image (MiniMax)", url: "https://minimax.io/blog/minimax-h3-image" },
];

/** A model's short name for the cards. */
export function tipName(id: string): string {
  return id === QWEN ? "Qwen-Image 2.1" : CATALOG_MODELS[id]?.name ?? id;
}

/** The profile the user's own Qwen files use counts as Qwen-Image 2.1. */
export const tipModelId = (profileId: string): string => (profileId === "qwen-image-2.1-user" ? QWEN : profileId);

/** Whether the model in use can do `task` (a pick, not a "can't"). */
export const canDo = (task: TipTask, profileId: string): boolean => TASK_GUIDES[task].picks.some((p) => p.id === tipModelId(profileId));

/** The hover card's line about the model in use: none when it is the first pick. */
export function currentNote(task: TipTask, profileId: string | undefined): string | null {
  if (!profileId) return null;
  const id = tipModelId(profileId);
  const g = TASK_GUIDES[task];
  if (g.cannot.includes(id)) return `${tipName(id)}, the model in use, can't do this.`;
  const i = g.picks.findIndex((p) => p.id === id);
  if (i === 0) return null;
  if (i > 0) return `In use: ${tipName(id)} (${g.picks[i].tag.toLowerCase()}).`;
  return null;
}
