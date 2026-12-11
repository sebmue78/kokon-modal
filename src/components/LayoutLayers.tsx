// Fork: the parts of a layout's layers besides areas: a paint layer (brush and eraser strokes
// on a canvas) and a picture layer (a photo or cut-out, moved and scaled on the canvas), plus the
// Layers panel that orders, hides, locks, renames and removes them.

import { ArrowDown, ArrowUp, Brush, Eraser, Eye, EyeOff, FolderOpen, Image as ImageIcon, LayoutTemplate, Lock, LockOpen, Plus, Trash2 } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api, urls } from "../lib/api";
import { MAX_LAYERS, MAX_PICTURES, drawStrokes, simplifyPath, type LayoutLayer, type LayoutPictureItem, type LayoutStroke, type Point } from "../lib/layout";
import { imageName } from "../lib/logic";
import { itemSource, sessionLabels, toastError, useStore } from "../lib/store";
import { Popover } from "./ui";

/** Brush colors: plain, distinct, and nameable in an area's text ("the red area"). */
export const PAINT_COLORS = ["#e5484d", "#f76b15", "#f5d90a", "#30a46c", "#12a594", "#3e63dd", "#8e4ec6", "#d6409f", "#8d6e52", "#ffffff", "#8b8d98", "#111111"];

export interface BrushState {
  color: string;
  /** Diameter, a fraction of the canvas' long side. */
  size: number;
  erase: boolean;
}

/** A paint layer: shows its strokes; takes the brush when `active`. */
export function PaintLayer(props: { layer: LayoutLayer; active: boolean; brush: BrushState; onStroke: (s: LayoutStroke) => void }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const live = useRef<LayoutStroke | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = ref.current?.parentElement;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const draw = () => {
    const c = ref.current;
    if (!c || !size.w || !size.h) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(size.w * dpr);
    c.height = Math.round(size.h * dpr);
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, c.width, c.height);
    drawStrokes(ctx, c.width, c.height, [...(props.layer.strokes ?? []), ...(live.current ? [live.current] : [])]);
  };
  useEffect(draw, [props.layer.strokes, size]);

  const at = (e: React.PointerEvent): Point => {
    const r = ref.current!.getBoundingClientRect();
    return [Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), Math.min(1, Math.max(0, (e.clientY - r.top) / r.height))];
  };
  const onDown = (e: React.PointerEvent) => {
    if (!props.active || e.button !== 0) return;
    e.preventDefault();
    ref.current!.setPointerCapture(e.pointerId);
    live.current = { color: props.brush.color, size: props.brush.size, erase: props.brush.erase || undefined, points: [at(e)] };
    draw();
  };
  const onMove = (e: React.PointerEvent) => {
    const s = live.current;
    if (!s) return;
    const p = at(e);
    const last = s.points[s.points.length - 1];
    const r = ref.current!.getBoundingClientRect();
    if (Math.hypot((p[0] - last[0]) * r.width, (p[1] - last[1]) * r.height) < 2) return;
    s.points.push(p);
    draw();
  };
  const onUp = () => {
    const s = live.current;
    live.current = null;
    if (!s) return;
    const r = ref.current!.getBoundingClientRect();
    // Fewer points, same shape (within half a screen pixel): smaller layouts to keep.
    const screen = s.points.map(([x, y]) => [x * r.width, y * r.height] as Point);
    const pts = s.points.length > 2 ? simplifyPath(screen, 0.5).map(([x, y]) => [x / r.width, y / r.height] as Point) : s.points;
    props.onStroke({ ...s, points: pts });
  };
  return (
    <canvas
      ref={ref}
      className={`paint-layer ${props.active ? "active" : ""} ${props.brush.erase ? "erase" : ""}`}
      style={{ ["--brush" as string]: props.brush.color }}
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onPointerCancel={onUp}
    />
  );
}

type PicDrag = { kind: "move" | "scale"; sx: number; sy: number; start: LayoutPictureItem };

/** A picture layer: the image at its place; moved by dragging, scaled from its corner (keeping its shape). */
export function PictureLayer(props: { layer: LayoutLayer; active: boolean; onChange: (p: LayoutPictureItem) => void; number?: number }) {
  const p = props.layer.picture!;
  const root = useRef<HTMLDivElement>(null);
  const drag = useRef<PicDrag | null>(null);
  const frac = (e: React.PointerEvent): Point => {
    const r = root.current!.parentElement!.getBoundingClientRect();
    return [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height];
  };
  const down = (kind: PicDrag["kind"]) => (e: React.PointerEvent) => {
    if (!props.active || e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const [x, y] = frac(e);
    drag.current = { kind, sx: x, sy: y, start: p };
  };
  const move = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const [x, y] = frac(e);
    const s = d.start;
    if (d.kind === "move") {
      // At least a tenth of it stays on the canvas.
      const nx = Math.min(1 - s.w * 0.1, Math.max(-s.w * 0.9, s.x + x - d.sx));
      const ny = Math.min(1 - s.h * 0.1, Math.max(-s.h * 0.9, s.y + y - d.sy));
      props.onChange({ ...s, x: nx, y: ny });
    } else {
      // Its shape kept: the new width from the larger of the two moves.
      const k = Math.max(0.05, Math.max((s.w + x - d.sx) / s.w, (s.h + y - d.sy) / s.h));
      const w = Math.min(3, s.w * k);
      props.onChange({ ...s, w, h: (s.h * w) / s.w });
    }
  };
  const up = () => (drag.current = null);
  return (
    <div
      ref={root}
      className={`picture-layer ${props.active ? "active" : ""}`}
      style={{ left: `${p.x * 100}%`, top: `${p.y * 100}%`, width: `${p.w * 100}%`, height: `${p.h * 100}%` }}
      onPointerDown={down("move")}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={up}
      title={props.active ? "Drag to move, the corner to scale" : undefined}
    >
      <img src={urls.source(p.source)} alt="" draggable={false} />
      {props.number != null && <span className="picture-num">{props.number}</span>}
      {props.active && <div className="picture-corner" onPointerDown={down("scale")} onPointerMove={move} onPointerUp={up} title="Drag to scale" />}
    </div>
  );
}

const KIND_ICON = { areas: LayoutTemplate, paint: Brush, picture: ImageIcon } as const;

/** The Layers panel: top layer first. */
export function LayersPanel(props: {
  layers: LayoutLayer[];
  activeId: string | null;
  setActive: (id: string) => void;
  setLayers: (f: (ls: LayoutLayer[]) => LayoutLayer[]) => void;
  onAddPicture: (source: string, width: number, height: number, name: string) => void;
  pictureAllowed: boolean;
}) {
  const { layers, setLayers } = props;
  const [renaming, setRenaming] = useState<string | null>(null);
  const pictures = layers.filter((l) => l.kind === "picture").length;
  const full = layers.length >= MAX_LAYERS;
  const patch = (id: string, p: Partial<LayoutLayer>) => setLayers((ls) => ls.map((l) => (l.id === id ? { ...l, ...p } : l)));
  const moveBy = (id: string, d: number) =>
    setLayers((ls) => {
      const i = ls.findIndex((l) => l.id === id);
      const j = i + d;
      if (i < 0 || j < 0 || j >= ls.length) return ls;
      const next = ls.slice();
      [next[i], next[j]] = [next[j], next[i]];
      return next;
    });
  const add = (kind: "areas" | "paint") => {
    const n = layers.filter((l) => l.kind === kind).length + 1;
    const layer: LayoutLayer = { id: `l${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`, name: kind === "areas" ? `Areas ${n}` : `Paint ${n}`, kind, visible: true, locked: false, ...(kind === "areas" ? { boxes: [] } : { strokes: [] }) };
    setLayers((ls) => [...ls, layer]);
    props.setActive(layer.id);
  };
  return (
    <aside className="layout-layers">
      <div className="layout-layers-head">
        <strong>Layers</strong>
        <span className="spacer" />
        <button className="icon-btn small" title="Add an areas layer: boxes and outlines with what goes there" disabled={full} onClick={() => add("areas")}>
          <LayoutTemplate size={15} />
        </button>
        <button className="icon-btn small" title="Add a paint layer: brush strokes for rough shapes and colors" disabled={full} onClick={() => add("paint")}>
          <Brush size={15} />
        </button>
        <AddPicture disabled={full || pictures >= MAX_PICTURES || !props.pictureAllowed} onPick={props.onAddPicture} full={pictures >= MAX_PICTURES} allowed={props.pictureAllowed} />
      </div>
      <div className="layout-layers-list">
        {layers
          .map((l, i) => ({ l, i }))
          .reverse()
          .map(({ l, i }) => {
            const Icon = KIND_ICON[l.kind];
            return (
              <div key={l.id} className={`layout-layer-row ${props.activeId === l.id ? "active" : ""} ${l.visible ? "" : "hidden"}`} onClick={() => props.setActive(l.id)}>
                {l.kind === "picture" && l.picture ? <img className="layer-thumb" src={urls.sourceThumb(l.picture.source)} alt="" /> : <Icon size={15} className="layer-kind" />}
                {renaming === l.id ? (
                  <input
                    className="layer-name-input"
                    autoFocus
                    defaultValue={l.name}
                    onClick={(e) => e.stopPropagation()}
                    onKeyDown={(e) => {
                      e.stopPropagation();
                      if (e.key === "Enter") (e.target as HTMLInputElement).blur();
                      if (e.key === "Escape") setRenaming(null);
                    }}
                    onBlur={(e) => {
                      const name = e.target.value.trim();
                      if (name) patch(l.id, { name: name.slice(0, 40) });
                      setRenaming(null);
                    }}
                  />
                ) : (
                  <span className="layer-name" title="Double-click to rename" onDoubleClick={() => setRenaming(l.id)}>
                    {l.name}
                  </span>
                )}
                <span className="layer-btns" onClick={(e) => e.stopPropagation()}>
                  <button className="icon-btn tiny" title={l.visible ? "Hide (left out of the image)" : "Show"} onClick={() => patch(l.id, { visible: !l.visible })}>
                    {l.visible ? <Eye size={13} /> : <EyeOff size={13} />}
                  </button>
                  <button className="icon-btn tiny" title={l.locked ? "Unlock" : "Lock (no changes)"} onClick={() => patch(l.id, { locked: !l.locked })}>
                    {l.locked ? <Lock size={13} /> : <LockOpen size={13} />}
                  </button>
                  <button className="icon-btn tiny" title="Move up" disabled={i === layers.length - 1} onClick={() => moveBy(l.id, 1)}>
                    <ArrowUp size={13} />
                  </button>
                  <button className="icon-btn tiny" title="Move down" disabled={i === 0} onClick={() => moveBy(l.id, -1)}>
                    <ArrowDown size={13} />
                  </button>
                  <button className="icon-btn tiny" title="Delete this layer" disabled={layers.length <= 1} onClick={() => setLayers((ls) => ls.filter((x) => x.id !== l.id))}>
                    <Trash2 size={13} />
                  </button>
                </span>
              </div>
            );
          })}
      </div>
    </aside>
  );
}

/** Adds a picture: a version from this project (cut-outs from the layers lab too), or a file. */
function AddPicture(props: { disabled: boolean; full: boolean; allowed: boolean; onPick: (source: string, width: number, height: number, name: string) => void }) {
  const session = useStore((s) => s.session);
  const labels = useMemo(() => sessionLabels(session), [session]);
  const fileRef = useRef<HTMLInputElement>(null);
  const title = !props.allowed
    ? "This model makes new images from text alone: it can't take pictures"
    : props.full
      ? `At most ${MAX_PICTURES} pictures`
      : "Add a picture layer: a photo or a cut-out the model shows as it is, at its place";
  const upload = async (files: FileList | null) => {
    const f = files?.[0];
    if (!f) return;
    try {
      const rec = await api.upload(f, f.name);
      props.onPick(`input:${rec.id}`, rec.width, rec.height, f.name.replace(/\.[^.]+$/, ""));
    } catch (e) {
      toastError(e);
    }
  };
  return (
    <>
      <input ref={fileRef} type="file" accept="image/*" hidden onChange={(e) => (upload(e.target.files), (e.target.value = ""))} />
      <Popover
        placement="bottom-end"
        trigger={(open, toggle) => (
          <button className={`icon-btn small ${open ? "active" : ""}`} title={title} disabled={props.disabled} onClick={toggle}>
            <ImageIcon size={15} />
            <Plus size={10} className="plus-badge" />
          </button>
        )}
      >
        {(close) => (
          <div className="add-menu">
            <div className="label">Add a picture</div>
            {session.length > 0 && (
              <div className="add-grid">
                {session.map((it) => {
                  const src = itemSource(it);
                  if (!src) return null;
                  const w = it.gen?.width ?? it.input?.width ?? 1;
                  const h = it.gen?.height ?? it.input?.height ?? 1;
                  return (
                    <button key={it.key} title={it.gen?.prompt ?? imageName(labels[it.key])} onClick={() => (props.onPick(src, w, h, imageName(labels[it.key]) || "Picture"), close())}>
                      <img src={urls.sourceThumb(src)} alt="" draggable={false} />
                      <span>{labels[it.key]}</span>
                    </button>
                  );
                })}
              </div>
            )}
            <button className="opt" onClick={() => (close(), fileRef.current?.click())}>
              <span className="check">
                <FolderOpen size={15} />
              </span>
              <span>Browse files…</span>
            </button>
          </div>
        )}
      </Popover>
    </>
  );
}

/** Brush, Eraser, color and size, for a paint layer. */
export function BrushTools(props: { brush: BrushState; setBrush: (b: BrushState) => void }) {
  const b = props.brush;
  return (
    <div className="group brush-tools">
      <button className={`pill ${!b.erase ? "on" : ""}`} onClick={() => props.setBrush({ ...b, erase: false })} title="Brush">
        <Brush size={14} /> Brush
      </button>
      <button className={`pill ${b.erase ? "on" : ""}`} onClick={() => props.setBrush({ ...b, erase: true })} title="Eraser: rubs out strokes of this layer">
        <Eraser size={14} /> Eraser
      </button>
      <span className="swatches" role="radiogroup" aria-label="Brush color">
        {PAINT_COLORS.map((c) => (
          <button
            key={c}
            className={`swatch ${b.color === c && !b.erase ? "on" : ""}`}
            style={{ background: c }}
            role="radio"
            aria-checked={b.color === c}
            aria-label={c}
            onClick={() => props.setBrush({ ...b, color: c, erase: false })}
          />
        ))}
        <label className="swatch custom" title="Another color" style={{ background: PAINT_COLORS.includes(b.color) ? undefined : b.color }}>
          <input type="color" value={b.color} onChange={(e) => props.setBrush({ ...b, color: e.target.value, erase: false })} />
        </label>
      </span>
      <label className="brush-size" title="Brush size">
        <span className="dot" style={{ width: 4 + b.size * 200, height: 4 + b.size * 200 }} />
        <input type="range" min={0.004} max={0.12} step={0.002} value={b.size} onChange={(e) => props.setBrush({ ...b, size: Number(e.target.value) })} />
      </label>
    </div>
  );
}
