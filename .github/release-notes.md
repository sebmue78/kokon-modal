**Kokon Modal 1.0 update: Layout with layers, brush and pictures, Preview, and sampling per model.**

- **Layout with layers.** The Layout editor (the Layout button next to the aspect ratio, for new
  images) has a Layers panel: add, order, hide, lock, rename and delete layers. Only the active layer
  takes clicks.
  - **Areas layers:** the boxes and outlines with what goes there, as before; several areas layers are
    numbered on from each other.
  - **Paint layers:** a brush and an eraser, 12 colors or any other, a size slider; Ctrl+Z takes back a
    stroke. The strokes go into the sketch that Qwen-Image 2.1, Fibo 2.0 Dev and Ideogram 4.6 read;
    a painting alone (with a prompt) is a layout too. FLUX.3, Krea 2 and MOSS-Image don't see paint,
    and the editor says so.
  - **Picture layers:** a version from the project (cut-outs from the Layers lab too) or a file,
    moved and scaled keeping its shape, with what it shows ("my dog"). Each is given to the model as a
    reference image and named in the prompt at its place. At most 3, with models that take references
    (not Krea 2 and MOSS-Image).
  - **Follow closely** (on by default): the image starts from the layout as plain color areas (softened
    to grey, no outlines or text), so places and sizes hold from the first step; a firmer/freer slider
    (0.85 of the steps by default). Works with every model that has Layout.
  - The sketch's areas are filled more clearly (30 %) with a thicker outline.
  - The layers are kept with the result and open again from it.
- **Ideogram 4.6 reads the layout as a sketch**, like Qwen-Image 2.1 (before: positions in words).
- **Preview.** A new eye button next to send (or Alt+Enter) renders a quick small version, about
  512×512, without Fix faces, for new images, edits and combines; the prompt stays in the box. On the
  preview: **Another preview** (same settings, new seed) and **Render full size**. A new image is drawn
  again at the size you chose from the enlarged preview (0.6 of the steps, with its seed and prompt),
  so it keeps its picture; the same seed alone draws a different picture at another size. Edits and
  combines run again at full size with the preview's seed.
- **Steps, CFG and sampler per model** in Settings → Models: empty fields keep the model's own (shown).
  A LoRA with its own steps and CFG still sets them while it is on; the image's notes say what was
  changed.
- **Fixed:** Again on an image made with a layout failed ("remove the images"); it now runs as it was.
