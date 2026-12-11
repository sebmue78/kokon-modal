import { describe, expect, it } from "vitest";
import { docBoxes, docPainted, docPictures, layoutLayers, newLayer, freehandOutline, simplifyPath, boxFromPoints, clampBox, moveVertex, near, shapeBox, layoutHint, MAX_BOXES, MIN_BOX, moveBox, resizeBox, sketchSize, usableBoxes, wrapText } from "./layout";
import { layoutCount, buildRequest, composerFromRecord, emptyComposer, layoutInUse, layoutRatio, needsPrompt, type Ref } from "./logic";
import type { GenerationRecord } from "./types";

const box = (x: number, y: number, w: number, h: number, text = "a cat") => ({ x, y, w, h, text });

describe("layout boxes", () => {
  it("draws, moves and resizes inside the image", () => {
    expect(boxFromPoints(0.8, 0.9, 0.2, 0.1)).toEqual(box(0.2, 0.1, 0.6000000000000001, 0.8, ""));
    expect(boxFromPoints(-1, -1, 2, 2)).toEqual(box(0, 0, 1, 1, ""));
    expect(moveBox(box(0.5, 0.5, 0.4, 0.4), 0.5, -0.9)).toEqual(box(0.6, 0, 0.4, 0.4));
    const r = resizeBox(box(0.2, 0.2, 0.4, 0.4), "se", 0.1, 0.1);
    expect(r.w).toBeCloseTo(0.5);
    expect(r.h).toBeCloseTo(0.5);
    // Dragging a corner past the opposite one keeps the minimum size instead of flipping.
    const f = resizeBox(box(0.2, 0.2, 0.4, 0.4), "nw", 0.9, 0.9);
    expect(f.x).toBeCloseTo(0.6 - MIN_BOX);
    expect(f.w).toBeCloseTo(MIN_BOX);
    expect(clampBox(box(0.9, 0.9, 0.5, 0.5)).x).toBeCloseTo(0.5);
  });

  it("keeps outlines with their bounding box", () => {
    const s = shapeBox([[0.2, 0.5], [0.6, 0.4], [0.7, 1.2], [0.1, 0.9]], "a lake");
    expect([s.x, s.y, s.h]).toEqual([0.1, 0.4, 0.6]);
    expect(s.w).toBeCloseTo(0.6);
    expect(s.points![2]).toEqual([0.7, 1]);
    // Moving and stretching take the points along.
    const m = moveBox(s, 0.2, 0);
    expect(m.x).toBeCloseTo(0.3);
    expect(m.points![0][0]).toBeCloseTo(0.4);
    const r = resizeBox(s, "se", -0.3, -0.3);
    expect(r.w).toBeCloseTo(0.3);
    expect(r.points![2][0]).toBeCloseTo(0.4);
    expect(r.points![2][1]).toBeCloseTo(0.7);
    // A point moved: a new bounding box.
    expect(moveVertex(s, 2, 0.9, 0.95).w).toBeCloseTo(0.8);
    expect(clampBox(s).points).toHaveLength(4);
    expect(usableBoxes([s])[0].points).toHaveLength(4);
    expect(usableBoxes([{ ...box(0, 0, 0.5, 0.5), points: [[0, 0], [1, 1]] }])[0].points).toBeUndefined();
  });

  it("closes an outline on its first point", () => {
    expect(near([0.5, 0.5], [0.505, 0.5], 1000, 1000)).toBe(true);
    expect(near([0.5, 0.5], [0.52, 0.5], 1000, 1000)).toBe(false);
  });

  it("sends only boxes with text, at most the limit", () => {
    expect(usableBoxes([box(0, 0, 0.5, 0.5, "  "), box(0.1, 0.1, 0.2, 0.2, " a dog ")])).toEqual([box(0.1, 0.1, 0.2, 0.2, "a dog")]);
    expect(usableBoxes(Array(20).fill(box(0, 0, 0.5, 0.5)))).toHaveLength(MAX_BOXES);
    expect(usableBoxes(undefined)).toEqual([]);
  });

  it("sizes the sketch and wraps its text", () => {
    expect(sketchSize(16 / 9)).toEqual({ width: 1024, height: 576 });
    expect(sketchSize(0.5)).toEqual({ width: 512, height: 1024 });
    expect(sketchSize(NaN)).toEqual({ width: 1024, height: 1024 });
    expect(wrapText("a red car on the left", 10, (s) => s.length)).toEqual(["a red car", "on the", "left"]);
  });

  it("says what the model does with it", () => {
    expect(layoutHint("native", "FLUX.3")).toContain("directly");
    expect(layoutHint("words", "Krea 2")).toContain("approximate");
    expect(layoutHint(undefined, "Qwen-Image 2.1")).toContain("sketch");
  });
});

describe("composer with a layout", () => {
  const ref: Ref = { key: "k", source: "input:a", width: 100, height: 100, name: "Image 1" };

  it("makes a new image from the prompt and the boxes", () => {
    const c = { ...emptyComposer(), prompt: "a beach", layout: [box(0, 0, 0.3, 0.3, "a seagull"), box(0.5, 0.5, 0.2, 0.2, "")] };
    expect(layoutInUse(c)).toBe(true);
    const r = buildRequest(c);
    expect(r.mode).toBe("generate");
    expect(r.images).toEqual([]);
    expect(r.layout).toEqual([box(0, 0, 0.3, 0.3, "a seagull")]);
    // Auto is drawn square.
    expect(r.aspect_ratio).toBe("1:1");
    expect(buildRequest({ ...c, aspect: "16:9" }).aspect_ratio).toBe("16:9");
    expect(layoutRatio({ ...c, aspect: "16:9" })).toBeCloseTo(16 / 9);
    expect(layoutRatio({ ...c, resolution: "custom", customWidth: 600, customHeight: 300 })).toBe(2);
    // The boxes can be the whole description.
    expect(needsPrompt({ ...c, prompt: "" })).toBe(false);
  });

  it("is not used with input images, nor without boxes", () => {
    const c = { ...emptyComposer(), prompt: "make it night", refs: [ref], layout: [box(0, 0, 0.3, 0.3)] };
    expect(layoutInUse(c)).toBe(false);
    expect(buildRequest(c).layout).toBeUndefined();
    expect(buildRequest(c).images).toEqual(["input:a"]);
    expect(buildRequest({ ...emptyComposer(), prompt: "x" }).layout).toBeUndefined();
    expect(needsPrompt({ ...emptyComposer(), layout: [box(0, 0, 0.3, 0.3, " ")] })).toBe(true);
  });

  it("reopens the layout without the sketch as a reference", () => {
    const g = {
      prompt: "a beach",
      mode: "compose",
      references: [{ input_id: "sketch", index: 0, width: 1024, height: 1024 }],
      request: { prompt: "a beach", mode: "compose", images: ["input:sketch"], layout: [box(0, 0, 0.3, 0.3, "a seagull")] },
    } as unknown as GenerationRecord;
    const c = composerFromRecord(g, emptyComposer());
    expect(c.refs).toEqual([]);
    expect(c.create).toBe(false);
    expect(c.layout).toEqual([box(0, 0, 0.3, 0.3, "a seagull")]);
  });
});

describe("freehand", () => {
  it("keeps the corners of a drawn shape and drops the points in between", () => {
    const line: [number, number][] = Array.from({ length: 50 }, (_, i) => [i, 0]);
    expect(simplifyPath(line, 1)).toEqual([[0, 0], [49, 0]]);
    const l: [number, number][] = [...line, ...Array.from({ length: 50 }, (_, i) => [49, i + 1] as [number, number])];
    expect(simplifyPath(l, 1)).toEqual([[0, 0], [49, 0], [49, 50]]);
  });

  it("turns a hand-drawn loop into an outline of a few points", () => {
    // A wobbly circle drawn on a 500 px canvas, back to its start.
    const path: [number, number][] = Array.from({ length: 400 }, (_, i) => {
      const t = (i / 399) * Math.PI * 2;
      const r = 0.3 + 0.002 * Math.sin(i * 7);
      return [0.5 + r * Math.cos(t), 0.5 + r * Math.sin(t)];
    });
    const pts = freehandOutline(path, 500, 500);
    expect(pts.length).toBeGreaterThan(8);
    expect(pts.length).toBeLessThanOrEqual(60);
    const b = shapeBox(pts);
    expect(b.w).toBeCloseTo(0.6, 1);
    // Too short, or a dot: no area.
    expect(freehandOutline([[0.1, 0.1], [0.2, 0.2]], 500, 500)).toEqual([]);
  });
});

describe("Paint area with areas", () => {
  const ref = { key: "k", source: "input:a", width: 100, height: 100, name: "Image 1" };
  it("sends the areas with a text as regions, and the boxes can be the whole description", () => {
    const c = { ...emptyComposer(), refs: [ref], mask: { inputId: "m", refKey: "k", areas: [box(0, 0, 0.3, 0.3, "a cat"), box(0.5, 0.5, 0.2, 0.2, "")] } };
    const r = buildRequest(c);
    expect(r.mask).toBe("input:m");
    expect(r.regions).toEqual([box(0, 0, 0.3, 0.3, "a cat")]);
    expect(needsPrompt(c)).toBe(false);
    // Without areas the prompt is needed again (except for a removal, Kokon's default action).
    const plain = { ...c, inpaintAction: "edit" as const, mask: { inputId: "m", refKey: "k" } };
    expect(buildRequest(plain).regions).toBeUndefined();
    expect(needsPrompt(plain)).toBe(true);
  });
});

describe("layout layers", () => {
  const areas = (boxes: ReturnType<typeof box>[], visible = true) => ({ ...newLayer("areas", "Areas"), boxes, visible });
  const paint = (visible = true, erase = false) => ({ ...newLayer("paint", "Paint"), visible, strokes: [{ color: "#f00", size: 0.03, points: [[0.1, 0.1], [0.2, 0.2]] as [number, number][], erase }] });
  const picture = (source: string, visible = true) => ({ ...newLayer("picture", "Dog"), visible, picture: { source, x: 0.5, y: 0.5, w: 0.3, h: 0.3, text: " my dog " } });

  it("sends the visible areas bottom first, the pictures and whether it is painted", () => {
    const doc = [areas([box(0, 0, 0.2, 0.2, "sky")]), paint(), picture("gen:d"), areas([box(0.5, 0, 0.2, 0.2, "sun"), box(0, 0, 0.1, 0.1, "")]), areas([box(0, 0.5, 0.2, 0.2, "hidden")], false)];
    expect(docBoxes(doc).map((b) => b.text)).toEqual(["sky", "sun"]);
    expect(docPictures(doc)).toEqual([{ source: "gen:d", x: 0.5, y: 0.5, w: 0.3, h: 0.3, text: "my dog" }]);
    expect([docPainted(doc), docPainted([paint(false)]), docPainted([paint(true, true)])]).toEqual([true, false, false]);
    const c = { ...emptyComposer(), prompt: "a meadow", layout: docBoxes(doc), layoutDoc: doc };
    const r = buildRequest(c);
    expect(r.layout?.map((b) => b.text)).toEqual(["sky", "sun"]);
    expect(r.layout_pictures?.[0].source).toBe("gen:d");
    expect(r.layout_painted).toBe(true);
    expect(r.layout_doc?.length).toBe(5);
    expect(r.mode).toBe("generate");
  });

  it("counts a painting or a picture alone as a layout; a painting still needs words", () => {
    const painted = { ...emptyComposer(), layoutDoc: [paint()] };
    expect([layoutInUse(painted), needsPrompt(painted)]).toEqual([true, true]);
    const pic = { ...emptyComposer(), layoutDoc: [picture("input:x")] };
    expect([layoutInUse(pic), needsPrompt(pic), layoutCount(pic)]).toEqual([true, false, 1]);
    expect(layoutInUse({ ...emptyComposer(), layoutDoc: [paint(false)] })).toBe(false);
  });

  it("opens older layouts as one areas layer, and a result's layers again", () => {
    const ls = layoutLayers(null, [box(0, 0, 0.5, 0.5, "x")]);
    expect(ls.map((l) => [l.kind, l.boxes?.length])).toEqual([["areas", 1]]);
    const doc = [paint(), picture("gen:d")];
    const g = { id: "g", mode: "compose", prompt: "p", references: [{ source: "input:s", width: 10, height: 10 }], request: { prompt: "p", mode: "compose", images: ["input:s", "gen:d"], layout: [], layout_doc: doc } } as unknown as GenerationRecord;
    const c = composerFromRecord(g, emptyComposer());
    expect(c.layoutDoc).toEqual(doc);
    expect(c.refs).toEqual([]);
  });
});
