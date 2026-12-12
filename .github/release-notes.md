**Kokon Modal 1.0 update: Layout fixes and Prompt+ for layouts.**

- **Fixed: area texts drawn onto the image.** With "Follow closely", Qwen-Image 2.1 copied the texts of the
  layout's areas onto the new image (it got the labelled sketch as a reference next to the layout it starts
  from). With "Follow closely" the labelled sketch is now left out: the image starts from the layout's areas,
  the areas' texts and places go into the prompt in words, and pictures placed on the layout stay reference
  images. Without "Follow closely" the sketch models get the sketch as before.
- **Painting with every model.** With "Follow closely" a painted layout reaches every model through the
  layout the image starts from, not only Qwen-Image 2.1, Fibo 2.0 Dev and Ideogram 4.6; a painting alone is a
  layout for them too.
- **Prompt+ with a layout writes the scene round the areas.** Prompt+ now gets the areas' texts and writes
  only the setting, style, light, colours, mood and camera: no places and no new main subjects, about 80
  words (about 150 in Detailed mode). Before, it placed things itself ("a hut in the centre"), which pulled
  against the areas, and its long text drowned the short area lines.
