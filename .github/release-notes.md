- **Prompt+ no longer loads a model twice.** SenseNova U1.6, Juggernaut Moss Turbo and MOSS-Image borrow
  another installed model (Qwen-Image 2.1 first) to write the Prompt+ prompt. With Prompt+ on, Kokon
  loaded the chosen model ahead of the first image, then unloaded it for the prompt writer and loaded it
  again. It now waits and loads it once, after the prompt is written; with Prompt+ off it still loads
  ahead as before. For SenseNova's 20 GB from a hard disk this saved over 7 minutes on the first image.
