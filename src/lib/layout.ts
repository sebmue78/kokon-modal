// Fork: Layout. Rectangles the user draws on a canvas the shape of the new image, each with what
// should appear there. Coordinates are fractions of the image (0..1 from the top left). How the
// model gets them is the service's job (crates/qls-core/src/layout.rs); the app draws the sketch
// for the models that read one (Qwen-Image 2.1, Fibo 2.0 Dev).

export interface LayoutBox {
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  /** An outline drawn point by point (polygonal lasso); the box is then its bounding box. */
  points?: [number, number][];
}

export type Point = [number, number];

/** How the model in use is told about a layout (the service's `LayoutStyle`). */
export type LayoutStyle = "sketch" | "native" | "words" | "none";

export const MAX_BOXES = 12;
/** Fork: the most pictures a layout places (the service's `MAX_PICTURES`). */
export const MAX_PICTURES = 3;
/** Fork: the most layers in a layout. */
export const MAX_LAYERS = 12;
/** The most areas in Paint area (the service's `MAX_REGIONS`: each has its own guide color). */
export const MAX_REGIONS_UI = 8;
/** The smallest box, as a fraction of the image side. */
export const MIN_BOX = 0.03;

const clamp01 = (v: number) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0);

/** The area of an outline: its bounding box, with the points kept. */
export function shapeBox(points: Point[], text = ""): LayoutBox {
  const ps = points.map(([x, y]) => [clamp01(x), clamp01(y)] as Point);
  const xs = ps.map((p) => p[0]);
  const ys = ps.map((p) => p[1]);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, w: Math.max(...xs) - x, h: Math.max(...ys) - y, text, points: ps };
}

/** Whether a point (fractions) is within `px` screen pixels of another, on a canvas `cw`×`ch`. */
export function near(a: Point, b: Point, cw: number, ch: number, px = 10): boolean {
  return Math.hypot((a[0] - b[0]) * cw, (a[1] - b[1]) * ch) <= px;
}

/** Ramer–Douglas–Peucker: the path with the points that keep its shape within `eps` (same units). */
export function simplifyPath(points: Point[], eps: number): Point[] {
  if (points.length < 3) return points.slice();
  const [a, b] = [points[0], points[points.length - 1]];
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const len = Math.hypot(dx, dy);
  let far = 0;
  let at = 0;
  for (let i = 1; i < points.length - 1; i++) {
    const p = points[i];
    const d = len > 0 ? Math.abs(dy * p[0] - dx * p[1] + b[0] * a[1] - b[1] * a[0]) / len : Math.hypot(p[0] - a[0], p[1] - a[1]);
    if (d > far) {
      far = d;
      at = i;
    }
  }
  if (far <= eps) return [a, b];
  const left = simplifyPath(points.slice(0, at + 1), eps);
  return [...left.slice(0, -1), ...simplifyPath(points.slice(at), eps)];
}

/** A freehand path (fractions of a `cw`×`ch` px canvas) as an outline: simplified to points
 * `px` apart in shape, at most `max` of them, the closing point dropped. Empty when too small. */
export function freehandOutline(path: Point[], cw: number, ch: number, px = 3.5, max = 48): Point[] {
  if (path.length < 3 || cw <= 0 || ch <= 0) return [];
  const screen = path.map(([x, y]) => [x * cw, y * ch] as Point);
  let eps = px;
  let out = simplifyPath(screen, eps);
  while (out.length > max) out = simplifyPath(screen, (eps *= 1.5));
  // The path ends where it started (or near): one point for both.
  if (out.length > 3 && Math.hypot(out[0][0] - out[out.length - 1][0], out[0][1] - out[out.length - 1][1]) <= px * 4) out = out.slice(0, -1);
  const pts = out.map(([x, y]) => [x / cw, y / ch] as Point);
  return pts.length >= 3 ? pts : [];
}

/** The outline with one point moved. */
export function moveVertex(b: LayoutBox, index: number, x: number, y: number): LayoutBox {
  const pts = (b.points ?? []).map((p, i) => (i === index ? ([x, y] as Point) : p));
  return shapeBox(pts, b.text);
}

/** The box kept inside the image and at least `MIN_BOX` in each direction. */
export function clampBox(b: LayoutBox): LayoutBox {
  if (b.points && b.points.length >= 3) return shapeBox(b.points, b.text);
  const w = Math.min(1, Math.max(MIN_BOX, clamp01(b.w)));
  const h = Math.min(1, Math.max(MIN_BOX, clamp01(b.h)));
  return { ...b, x: Math.min(clamp01(b.x), 1 - w), y: Math.min(clamp01(b.y), 1 - h), w, h };
}

/** The rectangle between two points (a drag), clamped. */
export function boxFromPoints(ax: number, ay: number, bx: number, by: number, text = ""): LayoutBox {
  const x0 = clamp01(Math.min(ax, bx));
  const y0 = clamp01(Math.min(ay, by));
  const x1 = clamp01(Math.max(ax, bx));
  const y1 = clamp01(Math.max(ay, by));
  return clampBox({ x: x0, y: y0, w: x1 - x0, h: y1 - y0, text });
}

export type Corner = "nw" | "ne" | "sw" | "se";

/** The box after dragging one corner by (dx, dy); the opposite corner stays. */
export function resizeBox(b: LayoutBox, corner: Corner, dx: number, dy: number): LayoutBox {
  const left = corner === "nw" || corner === "sw";
  const top = corner === "nw" || corner === "ne";
  const ax = left ? b.x + b.w : b.x;
  const ay = top ? b.y + b.h : b.y;
  const mx = (left ? b.x : b.x + b.w) + dx;
  const my = (top ? b.y : b.y + b.h) + dy;
  // Not past the opposite corner: the box keeps its minimum size instead of flipping.
  const px = left ? Math.min(mx, ax - MIN_BOX) : Math.max(mx, ax + MIN_BOX);
  const py = top ? Math.min(my, ay - MIN_BOX) : Math.max(my, ay + MIN_BOX);
  const next = boxFromPoints(ax, ay, px, py, b.text);
  if (!b.points?.length) return next;
  // An outline is stretched with its box.
  const sx = b.w > 0 ? next.w / b.w : 1;
  const sy = b.h > 0 ? next.h / b.h : 1;
  return { ...next, points: b.points.map(([x, y]) => [next.x + (x - b.x) * sx, next.y + (y - b.y) * sy] as Point) };
}

/** The box moved by (dx, dy), staying inside the image. */
export function moveBox(b: LayoutBox, dx: number, dy: number): LayoutBox {
  const x = Math.min(1 - b.w, Math.max(0, b.x + dx));
  const y = Math.min(1 - b.h, Math.max(0, b.y + dy));
  return { ...b, x, y, ...(b.points?.length ? { points: b.points.map(([px, py]) => [px + x - b.x, py + y - b.y] as Point) } : {}) };
}

/** Boxes worth sending: with text, inside the image, at most `MAX_BOXES`. */
export function usableBoxes(boxes: LayoutBox[] | undefined): LayoutBox[] {
  return (boxes ?? [])
    .filter((b) => b.text.trim())
    .slice(0, MAX_BOXES)
    .map((b) => {
      const c = clampBox(b);
      const r = (v: number) => Math.round(v * 10000) / 10000;
      const out: LayoutBox = { x: r(c.x), y: r(c.y), w: r(c.w), h: r(c.h), text: c.text.trim() };
      if (c.points && c.points.length >= 3) out.points = c.points.map(([x, y]) => [r(x), r(y)]);
      return out;
    });
}

/** Size of the sketch image: `long` px on the long side, the image's ratio. */
export function sketchSize(ratio: number, long = 1024): { width: number; height: number } {
  const r = Number.isFinite(ratio) && ratio > 0 ? ratio : 1;
  return r >= 1 ? { width: long, height: Math.max(16, Math.round(long / r)) } : { width: Math.max(16, Math.round(long * r)), height: long };
}

/** Colors of the boxes, one per number (also in the editor). */
export const BOX_COLORS = ["#e5484d", "#3e63dd", "#30a46c", "#f76b15", "#8e4ec6", "#12a594", "#d6409f", "#978365", "#0090ff", "#ab4aba", "#46a758", "#e54666"];

/** Wraps text into lines that fit `maxWidth` (measured by `measure`). */
export function wrapText(text: string, maxWidth: number, measure: (s: string) => number): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (measure(next) <= maxWidth || !line) line = next;
    else {
      lines.push(line);
      line = word;
    }
  }
  if (line) lines.push(line);
  return lines;
}

/** Draws the sketch: a plain background with each box outlined in its color, its number and
 * its text. The model is told to use it as a plan only. */
export function drawSketch(ctx: CanvasRenderingContext2D, width: number, height: number, boxes: LayoutBox[]) {
  ctx.fillStyle = SKETCH_BACKGROUND;
  ctx.fillRect(0, 0, width, height);
  boxes.forEach((b, i) => drawBox(ctx, width, height, b, i));
}

export const SKETCH_BACKGROUND = "#f2f2f2";

/** One numbered area of the sketch (number `i + 1`, color by `i`). */
function drawBox(ctx: CanvasRenderingContext2D, width: number, height: number, b: LayoutBox, i: number) {
  const unit = Math.max(width, height) / 1024;
  {
    const color = BOX_COLORS[i % BOX_COLORS.length];
    const x = b.x * width;
    const y = b.y * height;
    const w = b.w * width;
    const h = b.h * height;
    // Fork: a clearer fill (30 %) and outline, so the areas read as areas.
    ctx.fillStyle = `${color}4d`;
    ctx.lineWidth = 6 * unit;
    ctx.strokeStyle = color;
    if (b.points && b.points.length >= 3) {
      ctx.beginPath();
      b.points.forEach(([px, py], k) => (k ? ctx.lineTo(px * width, py * height) : ctx.moveTo(px * width, py * height)));
      ctx.closePath();
      ctx.fill();
      ctx.lineJoin = "round";
      ctx.stroke();
    } else {
      ctx.fillRect(x, y, w, h);
      ctx.strokeRect(x + 2 * unit, y + 2 * unit, w - 4 * unit, h - 4 * unit);
    }
    const pad = 10 * unit;
    let size = Math.max(12 * unit, Math.min(30 * unit, h / 5));
    ctx.textBaseline = "top";
    ctx.fillStyle = "#111";
    const label = `${i + 1}. ${b.text}`;
    let lines: string[] = [];
    // Smaller type until the text fits the box (down to a minimum).
    for (; size >= 12 * unit; size -= 2 * unit) {
      ctx.font = `600 ${size}px sans-serif`;
      lines = wrapText(label, w - 2 * pad, (s) => ctx.measureText(s).width);
      if (lines.length * size * 1.2 <= h - 2 * pad) break;
    }
    const max = Math.max(1, Math.floor((h - 2 * pad) / (size * 1.2)));
    const shown = lines.slice(0, max);
    if (b.points && b.points.length >= 3) {
      // An outline: the label in the middle of its area, on a light backing.
      const tw = Math.min(w - 2 * pad, Math.max(...shown.map((l) => ctx.measureText(l).width)));
      const th = shown.length * size * 1.2;
      const tx = x + (w - tw) / 2;
      const ty = y + (h - th) / 2;
      ctx.fillStyle = "rgba(255,255,255,0.75)";
      ctx.fillRect(tx - pad / 2, ty - pad / 2, tw + pad, th + pad / 2);
      ctx.fillStyle = "#111";
      shown.forEach((l, k) => ctx.fillText(l, tx, ty + k * size * 1.2, w - 2 * pad));
    } else shown.forEach((l, k) => ctx.fillText(l, x + pad, y + pad + k * size * 1.2, w - 2 * pad));
  }
}

/** The sketch as a PNG. */
export async function sketchPng(ratio: number, boxes: LayoutBox[]): Promise<Blob> {
  const { width, height } = sketchSize(ratio);
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Can't draw the layout sketch.");
  drawSketch(ctx, width, height, boxes);
  return await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("Can't draw the layout sketch."))), "image/png"));
}

// ---------------------------------------------------------------------------------------
// Fork: layers of a layout. Bottom first; each is areas (boxes with texts), paint (brush strokes)
// or a picture (a photo or cut-out placed on the canvas). The service gets the areas of the
// visible layers (`layout`), the pictures (`layout_pictures`) and, for the models that read it,
// all visible layers drawn as the sketch.
// ---------------------------------------------------------------------------------------

export interface LayoutStroke {
  color: string;
  /** Brush diameter, a fraction of the canvas' long side. */
  size: number;
  points: Point[];
  /** Rubs out the strokes under it (in its layer). */
  erase?: boolean;
}

export interface LayoutPictureItem {
  source: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** What it shows, optional ("my dog"). */
  text: string;
}

export type LayerKind = "areas" | "paint" | "picture";

export interface LayoutLayer {
  id: string;
  name: string;
  kind: LayerKind;
  visible: boolean;
  locked: boolean;
  boxes?: LayoutBox[];
  strokes?: LayoutStroke[];
  picture?: LayoutPictureItem;
}

let layerSeq = 0;
export const newLayerId = (): string => `l${Date.now().toString(36)}${(layerSeq++).toString(36)}`;

export function newLayer(kind: LayerKind, name: string, extra: Partial<LayoutLayer> = {}): LayoutLayer {
  return { id: newLayerId(), name, kind, visible: true, locked: false, ...(kind === "areas" ? { boxes: [] } : kind === "paint" ? { strokes: [] } : {}), ...extra };
}

/** The layers of a composer's layout: its document, or one areas layer with its boxes (older layouts). */
export function layoutLayers(doc: LayoutLayer[] | null | undefined, boxes: LayoutBox[] | undefined): LayoutLayer[] {
  if (doc?.length) return doc;
  return [{ ...newLayer("areas", "Areas"), boxes: boxes ?? [] }];
}

const shown = (doc: LayoutLayer[] | null | undefined, kind: LayerKind) => (doc ?? []).filter((l) => l.visible && l.kind === kind);

/** The areas the service gets: of the visible layers, bottom first. */
export function docBoxes(doc: LayoutLayer[] | null | undefined): LayoutBox[] {
  return usableBoxes(shown(doc, "areas").flatMap((l) => l.boxes ?? []));
}

/** The pictures the service gets: visible, bottom first, at most `MAX_PICTURES`. */
export function docPictures(doc: LayoutLayer[] | null | undefined): LayoutPictureItem[] {
  const r = (v: number) => Math.round(v * 10000) / 10000;
  return shown(doc, "picture")
    .map((l) => l.picture)
    .filter((p): p is LayoutPictureItem => !!p?.source)
    .slice(0, MAX_PICTURES)
    .map((p) => ({ source: p.source, x: r(p.x), y: r(p.y), w: r(p.w), h: r(p.h), text: p.text.trim() }));
}

/** Whether a visible layer has paint on it. */
export const docPainted = (doc: LayoutLayer[] | null | undefined): boolean => shown(doc, "paint").some((l) => (l.strokes ?? []).some((s) => !s.erase));

/** The doc as kept with the request: the parts that matter, rounded. */
export function docForRequest(doc: LayoutLayer[] | null | undefined): LayoutLayer[] | undefined {
  if (!doc?.length) return undefined;
  const r = (v: number) => Math.round(v * 10000) / 10000;
  return doc.map((l) => ({ ...l, strokes: l.strokes?.map((s) => ({ ...s, size: r(s.size), points: s.points.map(([x, y]) => [r(x), r(y)] as Point) })) }));
}

/** Draws one paint layer's strokes (with its eraser strokes) onto `ctx`. */
export function drawStrokes(ctx: CanvasRenderingContext2D, width: number, height: number, strokes: LayoutStroke[]) {
  const long = Math.max(width, height);
  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const s of strokes) {
    if (!s.points.length) continue;
    ctx.globalCompositeOperation = s.erase ? "destination-out" : "source-over";
    ctx.strokeStyle = s.color;
    ctx.fillStyle = s.color;
    const d = Math.max(1, s.size * long);
    if (s.points.length === 1) {
      ctx.beginPath();
      ctx.arc(s.points[0][0] * width, s.points[0][1] * height, d / 2, 0, Math.PI * 2);
      ctx.fill();
      continue;
    }
    ctx.lineWidth = d;
    ctx.beginPath();
    s.points.forEach(([x, y], k) => (k ? ctx.lineTo(x * width, y * height) : ctx.moveTo(x * width, y * height)));
    ctx.stroke();
  }
  ctx.restore();
}

/** Draws the layout's visible layers as the sketch, bottom first: pictures as they are, paint,
 * and the numbered areas (numbered as `docBoxes` sends them; pictures after them, as the service
 * names them). `images` holds the loaded pictures by source. */
export function drawLayoutDoc(ctx: CanvasRenderingContext2D, width: number, height: number, doc: LayoutLayer[], images: Map<string, CanvasImageSource>) {
  ctx.fillStyle = SKETCH_BACKGROUND;
  ctx.fillRect(0, 0, width, height);
  const boxes = docBoxes(doc);
  const pictures = docPictures(doc);
  let n = 0;
  for (const l of doc) {
    if (!l.visible) continue;
    if (l.kind === "picture" && l.picture) {
      const img = images.get(l.picture.source);
      const p = l.picture;
      if (img) ctx.drawImage(img, p.x * width, p.y * height, p.w * width, p.h * height);
      const k = pictures.findIndex((q) => q.source === p.source && Math.abs(q.x - p.x) < 1e-3 && Math.abs(q.y - p.y) < 1e-3);
      if (k >= 0) pictureTag(ctx, width, height, p, boxes.length + k + 1);
    } else if (l.kind === "paint" && l.strokes?.length) {
      const c = document.createElement("canvas");
      c.width = width;
      c.height = height;
      const pc = c.getContext("2d");
      if (pc) {
        drawStrokes(pc, width, height, l.strokes);
        ctx.drawImage(c, 0, 0);
      }
    } else if (l.kind === "areas") {
      for (const b of usableBoxes(l.boxes)) drawBox(ctx, width, height, b, n++);
    }
  }
}

/** A picture's number and text in the sketch, on a light tag at its top left. */
function pictureTag(ctx: CanvasRenderingContext2D, width: number, height: number, p: LayoutPictureItem, num: number) {
  const unit = Math.max(width, height) / 1024;
  const size = 22 * unit;
  const label = p.text.trim() ? `${num}. ${p.text.trim()}` : `${num}`;
  ctx.font = `600 ${size}px sans-serif`;
  ctx.textBaseline = "top";
  const tw = Math.min(ctx.measureText(label).width, Math.max(40 * unit, p.w * width - 12 * unit));
  const x = Math.max(0, p.x * width) + 6 * unit;
  const y = Math.max(0, p.y * height) + 6 * unit;
  ctx.fillStyle = "rgba(255,255,255,0.85)";
  ctx.fillRect(x - 4 * unit, y - 4 * unit, tw + 8 * unit, size * 1.2 + 6 * unit);
  ctx.fillStyle = "#111";
  ctx.fillText(label, x, y, tw);
}

/** Fork: "Follow the layout closely": the share of the steps drawn again from the guide (the service's
 * `GUIDE_STRENGTH`), and the guide's plain background. */
export const GUIDE_STRENGTH = 0.85;
const GUIDE_BACKGROUND = "#8c8c8c";

/** Fork: the guide the steps start from: the layout as plain areas, without outlines, numbers or
 * text: each area filled with its color softened towards grey (so it sets place and size more than
 * color), painted strokes and pictures as they are, bottom first. */
export function drawLayoutGuide(ctx: CanvasRenderingContext2D, width: number, height: number, doc: LayoutLayer[], images: Map<string, CanvasImageSource>) {
  ctx.fillStyle = GUIDE_BACKGROUND;
  ctx.fillRect(0, 0, width, height);
  let n = 0;
  for (const l of doc) {
    if (!l.visible) continue;
    if (l.kind === "picture" && l.picture) {
      const img = images.get(l.picture.source);
      const p = l.picture;
      if (img) ctx.drawImage(img, p.x * width, p.y * height, p.w * width, p.h * height);
    } else if (l.kind === "paint" && l.strokes?.length) {
      const c = document.createElement("canvas");
      c.width = width;
      c.height = height;
      const pc = c.getContext("2d");
      if (pc) {
        drawStrokes(pc, width, height, l.strokes);
        ctx.drawImage(c, 0, 0);
      }
    } else if (l.kind === "areas") {
      for (const b of usableBoxes(l.boxes)) {
        const color = BOX_COLORS[n++ % BOX_COLORS.length];
        const shape = () => {
          ctx.beginPath();
          if (b.points && b.points.length >= 3) {
            b.points.forEach(([px, py], k) => (k ? ctx.lineTo(px * width, py * height) : ctx.moveTo(px * width, py * height)));
            ctx.closePath();
          } else ctx.rect(b.x * width, b.y * height, b.w * width, b.h * height);
        };
        shape();
        ctx.fillStyle = color;
        ctx.globalAlpha = 0.5;
        ctx.fill();
        ctx.globalAlpha = 1;
      }
    }
  }
}

async function drawPng(ratio: number, doc: LayoutLayer[], load: (source: string) => Promise<CanvasImageSource>, draw: typeof drawLayoutDoc): Promise<Blob> {
  const { width, height } = sketchSize(ratio);
  const images = new Map<string, CanvasImageSource>();
  for (const p of docPictures(doc)) if (!images.has(p.source)) images.set(p.source, await load(p.source));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Can't draw the layout.");
  draw(ctx, width, height, doc, images);
  return await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("Can't draw the layout."))), "image/png"));
}

/** Fork: the guide as a PNG. */
export const layoutGuidePng = (ratio: number, doc: LayoutLayer[], load: (source: string) => Promise<CanvasImageSource>) => drawPng(ratio, doc, load, drawLayoutGuide);

/** The layout's sketch as a PNG; `load` gives a picture's image by its source. */
export async function layoutSketchPng(ratio: number, doc: LayoutLayer[], load: (source: string) => Promise<CanvasImageSource>): Promise<Blob> {
  const { width, height } = sketchSize(ratio);
  const images = new Map<string, CanvasImageSource>();
  for (const p of docPictures(doc)) if (!images.has(p.source)) images.set(p.source, await load(p.source));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Can't draw the layout sketch.");
  drawLayoutDoc(ctx, width, height, doc, images);
  return await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("Can't draw the layout sketch."))), "image/png"));
}

/** What the editor says about the model in use. */
export function layoutHint(style: LayoutStyle | undefined, model: string): string {
  switch (style) {
    case "native":
      return `${model} reads the boxes directly.`;
    case "words":
      return `${model} gets the positions in words: placement is approximate.`;
    case "none":
      return `${model} makes no new images, so it can't follow a layout.`;
    default:
      return `${model} gets the layout as a sketch to follow.`;
  }
}
