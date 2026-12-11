// Fork: Layout editor. Areas on a canvas the shape of the new image (the composer's aspect
// ratio); each says what should appear there. The areas are drawn with `AreaLayer`: Rectangle,
// Outline (point by point) or Freehand.

import { Check, ChevronDown, Lasso, LayoutTemplate, PenTool, Square, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { GUIDE_STRENGTH, MAX_BOXES, docBoxes, docPainted, docPictures, layoutHint, layoutLayers, newLayer, type LayoutLayer } from "../lib/layout";
import { aspectLabel, layoutRatio } from "../lib/logic";
import { modelLabel } from "../lib/models";
import { focusPrompt, setState, updateComposer, useStore } from "../lib/store";
import { AreaLayer, type AreaTool } from "./AreaLayer";
import { BrushTools, LayersPanel, PAINT_COLORS, PaintLayer, PictureLayer, type BrushState } from "./LayoutLayers";
import { AspectGrid, pickAspect, RatioIcon } from "./SizeMenus";
import { IconButton, Popover } from "./ui";

const TOOL_KEY = "kokonModal.layoutTool";
const loadTool = (): AreaTool => {
  try {
    const t = localStorage.getItem(TOOL_KEY);
    return t === "lasso" || t === "free" ? t : "rect";
  } catch {
    return "rect";
  }
};
const saveTool = (t: AreaTool) => {
  try {
    localStorage.setItem(TOOL_KEY, t);
  } catch {
    // the tool just isn't remembered
  }
};

export const AREA_TOOLS: { value: AreaTool; label: string; title: string; icon: typeof Square }[] = [
  { value: "rect", label: "Rectangle", title: "Rectangle: drag on the canvas", icon: Square },
  { value: "lasso", label: "Outline", title: "Outline: click point by point, close on the first point", icon: PenTool },
  { value: "free", label: "Freehand", title: "Freehand: drag around the area, it closes when you let go", icon: Lasso },
];

/** What to do with the tool in use, for the editor's header. */
export function toolHint(tool: AreaTool, what: string): string {
  if (tool === "lasso") return `Click point by point; click the first point again (or double-click) to close the area, then write ${what}.`;
  if (tool === "free") return `Hold the mouse and draw around the area; it closes when you let go. Then write ${what}.`;
  return `Drag to draw a box, then write ${what}.`;
}

export function LayoutEditor() {
  const c = useStore((s) => s.composer);
  const style = useStore((s) => s.status?.profile.layout);
  const profile = useStore((s) => s.status?.profile);
  const refsOk = useStore((s) => s.status?.profile.multi_reference !== false);
  const model = modelLabel({ model: profile?.model ?? "", source: profile?.source ?? "official" }).name;
  // Fork: the layout's layers, bottom first; the active one takes the clicks.
  const [layers, setLayersState] = useState<LayoutLayer[]>(() => layoutLayers(c.layoutDoc, c.layout));
  const setLayers = useCallback((f: (ls: LayoutLayer[]) => LayoutLayer[]) => setLayersState(f), []);
  const [activeId, setActiveId] = useState<string | null>(() => {
    const ls = layoutLayers(c.layoutDoc, c.layout);
    return ls[ls.length - 1]?.id ?? null;
  });
  const active = layers.find((l) => l.id === activeId) ?? layers[layers.length - 1];
  const [brush, setBrushState] = useState<BrushState>(loadBrush);
  const setBrush = (b: BrushState) => (setBrushState(b), saveBrush(b));
  const stageRef = useRef<HTMLDivElement>(null);
  const [stage, setStage] = useState({ w: 800, h: 600 });
  const [tool, setToolState] = useState<AreaTool>(loadTool);
  const [drawing, setDrawing] = useState<number | null>(null);
  const setTool = (t: AreaTool) => (setToolState(t), saveTool(t));

  useLayoutEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setStage({ w: el.clientWidth - 48, h: el.clientHeight - 32 }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  useEffect(() => {
    // Esc leaves a text field, then closes (an outline being drawn takes it first, in AreaLayer).
    // Ctrl+Z takes back the last stroke of the paint layer in use.
    const onKey = (e: KeyboardEvent) => {
      const typing = document.activeElement instanceof HTMLTextAreaElement || document.activeElement instanceof HTMLInputElement;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !typing) {
        const id = activeRef.current;
        e.preventDefault();
        setLayersState((ls) => ls.map((l) => (l.id === id && l.kind === "paint" && !l.locked ? { ...l, strokes: (l.strokes ?? []).slice(0, -1) } : l)));
        return;
      }
      if (e.key !== "Escape") return;
      if (typing) (document.activeElement as HTMLElement).blur();
      else setState({ overlay: null });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const activeRef = useRef<string | null>(null);
  activeRef.current = active?.id ?? null;

  const guide = c.layoutGuide === undefined ? GUIDE_STRENGTH : c.layoutGuide;
  const ratio = layoutRatio(c);
  const scale = Math.max(1, Math.min(stage.w / ratio, stage.h));
  const ch = Math.round(scale);
  const cw = Math.round(scale * ratio);
  const allBoxes = layers.filter((l) => l.kind === "areas").flatMap((l) => l.boxes ?? []);
  const full = allBoxes.length >= MAX_BOXES;
  const none = style === "none";
  const sketchModel = (style ?? "sketch") === "sketch";

  const patch = (id: string, p: Partial<LayoutLayer>) => setLayers((ls) => ls.map((l) => (l.id === id ? { ...l, ...p } : l)));
  const addPicture = (source: string, width: number, height: number, name: string) => {
    // Half the canvas' height (or less, to fit), in the middle, its own shape.
    const a = width / Math.max(1, height) / ratio;
    let h = 0.5;
    let w = h * a;
    if (w > 0.8) [w, h] = [0.8, 0.8 / a];
    const layer = newLayer("picture", name.slice(0, 40) || "Picture", { picture: { source, x: (1 - w) / 2, y: (1 - h) / 2, w, h, text: "" } });
    setLayers((ls) => [...ls, layer]);
    setActiveId(layer.id);
  };

  const done = () => {
    const kept = layers.map((l) => (l.kind === "areas" ? { ...l, boxes: (l.boxes ?? []).filter((b) => b.text.trim()) } : l));
    const plain = kept.length === 1 && kept[0].kind === "areas" && kept[0].visible;
    updateComposer({ layout: docBoxes(kept), layoutDoc: plain ? null : kept });
    setState({ overlay: null });
    focusPrompt();
  };
  const empty = allBoxes.filter((b) => !b.text.trim()).length;
  const aspect = c.resolution === "custom" ? aspectLabel(c.customWidth, c.customHeight) : c.aspect === "auto" ? "1:1" : c.aspect;
  const pictureNumbers = new Map(docPictures(layers).map((p, k) => [`${p.source}@${p.x.toFixed(3)},${p.y.toFixed(3)}`, docBoxes(layers).length + k + 1]));

  // Areas layers are numbered on from the ones below them.
  let numberFrom = 0;
  const head =
    active?.kind === "paint"
      ? "Paint rough shapes and colors; say in an area or the prompt what they are (\"the blue area is a lake\")."
      : active?.kind === "picture"
        ? "Drag the picture to place it, its corner to scale it, and say below what it shows."
        : `${toolHint(tool, "what goes there")} The prompt describes the whole scene.`;

  return (
    <div className="overlay">
      <div className="overlay-head">
        <h2>Layout</h2>
        <span className="muted">{none ? layoutHint(style, model) : active?.locked ? "This layer is locked." : head}</span>
        <span className="spacer" />
        <IconButton title="Cancel (Esc)" onClick={() => setState({ overlay: null })}>
          <X size={18} />
        </IconButton>
      </div>
      <div className="layout-body">
        <div className="editor-stage" ref={stageRef}>
          <div className="layout-area" style={{ width: cw, height: ch }}>
            {layers.map((l) => {
              const on = l.id === active?.id && !l.locked && !none;
              const from = numberFrom;
              if (l.kind === "areas") numberFrom += (l.boxes ?? []).length;
              if (!l.visible) return null;
              return (
                <div key={l.id} className={`layout-layer ${on ? "on" : ""}`}>
                  {l.kind === "areas" && (
                    <AreaLayer
                      boxes={l.boxes ?? []}
                      setBoxes={(f) => setLayers((ls) => ls.map((x) => (x.id === l.id ? { ...x, boxes: f(x.boxes ?? []) } : x)))}
                      tool={on ? tool : null}
                      full={full}
                      numberFrom={from}
                      placeholder="What goes here…"
                      onDrawing={on ? setDrawing : undefined}
                      empty={
                        on &&
                        !allBoxes.length && (
                          <div className="layout-empty">
                            {tool === "rect" ? <LayoutTemplate size={28} /> : <Lasso size={28} />}
                            <span>{tool === "lasso" ? "Click to set the first point" : tool === "free" ? "Draw around an area" : "Drag to draw a box"}</span>
                          </div>
                        )
                      }
                    />
                  )}
                  {l.kind === "paint" && <PaintLayer layer={l} active={on} brush={brush} onStroke={(st) => setLayers((ls) => ls.map((x) => (x.id === l.id ? { ...x, strokes: [...(x.strokes ?? []), st] } : x)))} />}
                  {l.kind === "picture" && l.picture && (
                    <PictureLayer layer={l} active={on} number={pictureNumbers.get(`${l.picture.source}@${l.picture.x.toFixed(3)},${l.picture.y.toFixed(3)}`)} onChange={(p) => patch(l.id, { picture: p })} />
                  )}
                </div>
              );
            })}
          </div>
        </div>
        <LayersPanel layers={layers} activeId={active?.id ?? null} setActive={setActiveId} setLayers={setLayers} onAddPicture={addPicture} pictureAllowed={refsOk && !none} />
      </div>
      <div className="editor-tools layout-tools">
        {active?.kind === "areas" && <AreaToolPicker tool={tool} setTool={setTool} />}
        {active?.kind === "paint" && <BrushTools brush={brush} setBrush={setBrush} />}
        {active?.kind === "picture" && active.picture && (
          <label className="picture-text">
            <span>It shows</span>
            <input
              value={active.picture.text}
              placeholder="e.g. my dog (optional)"
              onKeyDown={(e) => e.stopPropagation()}
              onChange={(e) => patch(active.id, { picture: { ...active.picture!, text: e.target.value } })}
            />
          </label>
        )}
        {!none && (
          <div className="group layout-guide" title="Follow the layout closely: the image starts from the layout as plain color areas, so places and sizes are set from the first step. Firmer keeps more of it (and a little of its colors); freer lets the model change more.">
            <label className="switch-row">
              <input type="checkbox" checked={guide != null} onChange={(e) => updateComposer({ layoutGuide: e.target.checked ? GUIDE_STRENGTH : null })} />
              <span>Follow closely</span>
            </label>
            {guide != null && (
              <label className="guide-slider">
                <span className="muted">firmer</span>
                <input type="range" min={0.6} max={0.97} step={0.01} value={guide} onChange={(e) => updateComposer({ layoutGuide: Number(e.target.value) })} />
                <span className="muted">freer</span>
                <span className="guide-value">{Math.round(guide * 100)}%</span>
              </label>
            )}
          </div>
        )}
        <div className="group">
          <Popover
            className="wide"
            trigger={(open, toggle) => (
              <button className={`pill ${open ? "on" : ""}`} onClick={toggle} title="Aspect ratio of the new image">
                <RatioIcon ratio={ratio} size={15} />
                {aspect}
                <ChevronDown size={13} />
              </button>
            )}
          >
            {(close) => <AspectGrid value={aspect} onPick={(r) => (pickAspect(r === "auto" ? "1:1" : r), close())} />}
          </Popover>
          {active && !active.locked && active.kind !== "picture" && (
            <IconButton
              title={active.kind === "paint" ? "Clear this paint layer" : "Delete all areas of this layer"}
              onClick={() => patch(active.id, active.kind === "paint" ? { strokes: [] } : { boxes: [] })}
            >
              <Trash2 size={17} />
            </IconButton>
          )}
        </div>
        <span className="muted layout-hint">
          {full ? `At most ${MAX_BOXES} areas. ` : ""}
          {drawing != null ? (drawing < 3 ? "An outline needs at least 3 points. " : "Click the first point to close the area (Backspace: undo a point, Esc: stop). ") : ""}
          {empty ? `${empty === 1 ? "An area" : `${empty} areas`} without text will be left out. ` : ""}
          {!sketchModel && guide == null && docPainted(layers) ? `${model} doesn't see the painting without Follow closely. ` : ""}
          {!none && layoutHint(style, model)}
        </span>
        <button className="btn primary" disabled={none} onClick={done}>
          <Check size={15} /> Done
        </button>
      </div>
    </div>
  );
}

const BRUSH_KEY = "kokonModal.layoutBrush";
function loadBrush(): BrushState {
  try {
    const b = JSON.parse(localStorage.getItem(BRUSH_KEY) || "null") as BrushState | null;
    if (b && typeof b.color === "string" && typeof b.size === "number") return { color: b.color, size: Math.min(0.12, Math.max(0.004, b.size)), erase: false };
  } catch {
    // the default brush
  }
  return { color: PAINT_COLORS[5], size: 0.03, erase: false };
}
function saveBrush(b: BrushState) {
  try {
    localStorage.setItem(BRUSH_KEY, JSON.stringify({ color: b.color, size: b.size }));
  } catch {
    // the brush just isn't remembered
  }
}

/** Rectangle, Outline, Freehand. */
export function AreaToolPicker({ tool, setTool, compact }: { tool: AreaTool | null; setTool: (t: AreaTool) => void; compact?: boolean }) {
  return (
    <div className="group layout-toolset" role="radiogroup" aria-label="Area tool">
      {AREA_TOOLS.map((t) => (
        <button key={t.value} className={`pill ${tool === t.value ? "on" : ""}`} role="radio" aria-checked={tool === t.value} onClick={() => setTool(t.value)} title={t.title} aria-label={t.label}>
          <t.icon size={14} />
          {!compact && ` ${t.label}`}
        </button>
      ))}
    </div>
  );
}
