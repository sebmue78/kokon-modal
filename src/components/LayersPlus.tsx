// Fork: Layer+ (crates/qls-core/src/layers_plus.rs): the AI splits the image into transparent layers
// with Ming-Image-0.2-Design-Layer, hidden parts and background filled in. The objects picked in the
// layers lab become its boxes (front to back); with none picked it chooses the layers itself. Its
// files (about 19 GB) are downloaded here the first time.

import { Download, Layers, Loader2, Sparkles, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { formatBytes, installProgress } from "../lib/logic";
import { toastError } from "../lib/store";
import type { InstallStatus, LayersPlusStatus } from "../lib/types";
import { IconButton, Switch } from "./ui";

export interface LayersPlusPick {
  count: number;
  detail: boolean;
  /** The layers in words, front to back (one per line, or "Layer 1: … Layer 2: …"). */
  layers: string[];
}

/** The described layers as the service reads them (layers_plus.rs `described`), for the count shown. */
export function describedLayers(text: string): string[] {
  const parts = /layer\s*\d+\s*:/i.test(text) ? text.split(/layer\s*\d+\s*:/i) : text.split("\n");
  const out = parts.map((p) => p.trim().replace(/\.+$/, "").trim()).filter(Boolean);
  if (!out.length) return out;
  const bg = /background/i.test(out[out.length - 1]);
  return [...out.slice(0, bg ? 8 : 7), ...(bg ? [] : ["The remaining background"])];
}

export function LayersPlusDialog({ objects, onGo, onCancel }: { objects: number; onGo: (p: LayersPlusPick) => void; onCancel: () => void }) {
  const [st, setSt] = useState<LayersPlusStatus | null>(null);
  const [inst, setInst] = useState<InstallStatus | null>(null);
  const [count, setCount] = useState(4);
  const [detail, setDetail] = useState(false);
  const [text, setText] = useState("");
  const described = objects ? [] : describedLayers(text);
  const go = useRef<HTMLButtonElement>(null);
  const load = () => api.layersPlus().then(setSt, toastError);
  useEffect(() => {
    load();
    api.installStatus().then((i) => i.running && i.preset === "layers-plus" && setInst(i), () => {});
  }, []);
  const running = !!inst?.running;
  useEffect(() => {
    if (!running) return;
    const t = window.setInterval(
      () =>
        api.installStatus().then((i) => {
          setInst(i);
          if (!i.running) {
            load();
            const failed = i.items.find((x) => x.state === "failed");
            if (failed) toastError(new Error(`${failed.label}: ${failed.error ?? "download failed"}`));
          }
        }, () => {}),
      500,
    );
    return () => window.clearInterval(t);
  }, [running]);
  useEffect(() => {
    if (st?.installed) go.current?.focus();
  }, [st?.installed]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopImmediatePropagation();
      onCancel();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onCancel]);

  const download = async () => {
    try {
      setInst(await api.downloadLayersPlus());
    } catch (e) {
      toastError(e);
    }
  };
  const pct = running && inst ? Math.floor(installProgress(inst.items).frac * 100) : null;
  const layers = objects ? objects + 1 : described.length || count;

  return (
    <div className="modal-scrim" onPointerDown={(e) => e.target === e.currentTarget && onCancel()}>
      <div className="split-choice" role="dialog" aria-modal="true" aria-labelledby="layers-plus-title">
        <span className="split-choice-close">
          <IconButton title="Back (Esc)" onClick={onCancel}>
            <X size={18} />
          </IconButton>
        </span>
        <h2 id="layers-plus-title">
          <Sparkles size={18} /> Layer+
        </h2>
        <p className="split-choice-lead">
          The AI splits the image into layers and fills in what each one hides: whole objects, and a background without holes.{" "}
          {objects
            ? `Your ${objects} picked object${objects === 1 ? "" : "s"} become${objects === 1 ? "s" : ""} the layers, in the order of the list, plus the background.`
            : "Nothing is picked: describe the layers in words, or let it choose them itself. Picking objects first marks them exactly."}
        </p>
        {!objects && (
          <label className="layers-describe">
            Describe the layers <span className="muted">(optional, front to back; a background layer is added)</span>
            <textarea
              rows={4}
              value={text}
              placeholder={"Layer 1: The tree\nLayer 2: The lake\nLayer 3: The cottage"}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => e.stopPropagation()}
            />
          </label>
        )}
        {!objects && !described.length && (
          <label className="layers-opt">
            Layers
            <input type="range" min={2} max={8} value={count} onChange={(e) => setCount(Number(e.target.value))} />
            <span>{count}</span>
          </label>
        )}
        <div className="field-row">
          <span>
            Fine detail
            <span className="muted"> · draws at about 1 MP instead of 0.25 MP: cleaner edges and fill, about four times slower</span>
          </span>
          <Switch on={detail} onChange={setDetail} />
        </div>
        <p className="muted" style={{ margin: 0 }}>
          Where a layer shows in your image it keeps your image's pixels; only what was hidden is drawn by the AI. Uses Ming-Image-0.2-Design-Layer by inclusionAI (MIT).
        </p>
        <div className="split-choice-foot">
          {!st ? (
            <span>
              <Loader2 size={13} className="spin" /> Checking…
            </span>
          ) : st.installed ? (
            <>
              <span>
                {layers} layers{detail ? " · fine detail" : ""}
              </span>
              <button ref={go} className="btn primary" onClick={() => onGo({ count, detail, layers: described.length ? text.split("\n").filter((l) => l.trim()) : [] })}>
                <Layers size={15} /> Split with Layer+
              </button>
            </>
          ) : (
            <>
              <span>{pct !== null ? `Downloading… ${pct}%` : `Needs a one-time download of ${formatBytes(st.missing_bytes)}.`}</span>
              <button className="btn primary" disabled={running} onClick={download}>
                {running ? <Loader2 size={15} className="spin" /> : <Download size={15} />} Download Layer+
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
