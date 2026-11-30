import { describe, expect, it } from "vitest";
import { CATALOG_MODELS, downloadQuestion } from "./models";

describe("catalog model notices", () => {
  it("asks about MiniMax H3's licence before its download", () => {
    const q = downloadQuestion("minimax-h3-image", "MiniMax H3 Image");
    for (const w of ["Experimental", "European Union", "United Kingdom", "South Korea", "USA", "huggingface.co/MiniMaxAI/MiniMax-H3-Image", "Download it now?"]) expect(q).toContain(w);
    expect(CATALOG_MODELS["minimax-h3-image"].hint).toContain("licence");
  });
  it("keeps the plain question for the others", () => {
    expect(downloadQuestion("sensenova-u1.6", "SenseNova U1.6")).toBe("SenseNova U1.6 is not downloaded yet. Download it now? Kokon Modal switches to it when the download is done.");
  });
});
