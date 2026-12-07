**Kokon Modal 1.0 update: sharper faces in edits, and which model for what.**

- **Sharper faces and detail in edits of whole photos.** An edit used to redraw the whole photo at the model's
  size, about 1 MP at Fast, and enlarge it back: in group photos small faces came back with smeared eyes.
  - Kokon Modal now puts your original back wherever the edit changed nothing, with a soft edge, and takes the
    model's colour cast off the changed parts so they match. "Replace the background" or "remove the shadows"
    leave the people as sharp as in your photo; a note on the result says how much was kept. The model often
    zooms or shifts the picture a little, so the original is first fitted onto the result; a blurred
    background counts as changed. Edits that change the whole picture (a new style, another season) stay as
    they are. Tested on edits of 3169×2113 and 3024×4032 photos. Settings → General → "Keep what an edit
    didn't change" turns it off.
  - At Fast, a photo that would be enlarged more than 1.5 times per side is rendered at Balanced instead, with a
    note: small faces get about twice the pixels. Balanced and Quality are unchanged.
  - For new images with many small people, choose Balanced or Quality: the eyes of small faces need pixels.

- **Model tips.** Hover New image, Edit image, Add image, Paint area or Expand for a moment, and a card shows the
  best models for that job, with one line on each and a note when the model in use can't do it. "Compare all
  models" opens an overlay with every model Kokon Modal offers for that job: what it is good at, what to watch
  out for, speed, download size and licence, and a button to switch to it or download it. Models that can't do
  the job are listed with what to use instead.
- **New image** in the sidebar shows the same card, and the empty stage of a new image shows the tips for new
  images as a card of its own, closed with its X (Settings → General → Model tips brings it back).
- **Where the tips come from:** Kokon Modal's own tests on an RTX 3090, the makers' model cards and reports, and
  early user reports (Reddit, published reviews); each model's entry says which, and the overlay links the
  sources.
- The tips can be turned off in Settings → General → Model tips. They work with the mouse and the keyboard; on a
  phone they stay in Settings.
