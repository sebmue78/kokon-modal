import { Download, Loader2, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { formatBytes, installProgress } from "../lib/logic";
import { refreshStatus, toastError, toastInfo } from "../lib/store";
import type { InstallStatus, PromptPlusWriter, PromptWriterStatus } from "../lib/types";
import { Switch } from "./ui";

/** Fork: the opt-in Prompt+ writer, Gemma 4 12B in llama.cpp. Turning it on saves the choice and
 * downloads what is missing; until the files are there the built-in writer keeps writing. Applies
 * at once (`apply`, like the upscaler options), so Settings' Save keeps it too. */
export function PromptWriterControls(props: { value: PromptPlusWriter; apply: (v: PromptPlusWriter) => Promise<void> }) {
  const [st, setSt] = useState<PromptWriterStatus | null>(null);
  const [inst, setInst] = useState<InstallStatus | null>(null);
  const load = () => api.promptWriter().then(setSt, () => {});
  useEffect(() => {
    load();
    api.installStatus().then((i) => i.running && i.preset === "prompt-writer" && setInst(i), () => {});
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
            refreshStatus();
            const failed = i.items.find((x) => x.state === "failed");
            if (failed) toastError(new Error(`${failed.label}: ${failed.error ?? "download failed"}`));
            else toastInfo("Gemma 4 is installed: Prompt+ now writes with it.");
          }
        }, () => {}),
      500,
    );
    return () => window.clearInterval(t);
  }, [running]);

  const on = props.value === "gemma4";
  const download = async () => {
    try {
      setInst(await api.downloadPromptWriter());
    } catch (e) {
      toastError(e);
    }
  };
  const toggle = async (v: boolean) => {
    await props.apply(v ? "gemma4" : "builtin");
    if (v && st && st.missing_bytes > 0) await download();
    load();
  };
  const remove = async () => {
    if (!window.confirm("Delete Gemma 4 and its llama.cpp engine? Prompt+ goes back to the built-in writer.")) return;
    try {
      const r = await api.removePromptWriter();
      toastInfo(`Deleted (${formatBytes(r.freed_bytes)} freed)`);
      await props.apply("builtin");
      load();
    } catch (e) {
      toastError(e);
    }
  };
  const installed = !!st && st.missing_bytes === 0;
  const pct = running && inst ? Math.floor(installProgress(inst.items).frac * 100) : null;
  return (
    <>
      <div className="field-row">
        <span>Write with Gemma 4 (larger, more accurate)</span>
        <Switch on={on} onChange={(v) => void toggle(v)} />
      </div>
      <span className="muted" style={{ marginTop: -10 }}>
        Gemma 4 12B follows the instructions more closely than the models' own language models, sees your images with every model and reads painted areas right. It runs
        in llama.cpp next to the image model: {st ? formatBytes(st.items.reduce((a, i) => a + i.size, 0)) : "about 8 GB"} to download, about 11 GB of graphics memory while
        it writes (with less free memory it also uses the computer's RAM and is slower), and each Prompt+ takes 5 to 15 seconds longer. Gemma 4 is licensed under Apache 2.0.
      </span>
      {on && !installed && (
        <div className="field-row">
          <span className="muted">{pct !== null ? `Downloading… ${pct}%` : "Not installed yet: until then the built-in writer is used."}</span>
          <button className="btn" disabled={running} onClick={download}>
            {running ? <Loader2 className="spin" size={14} /> : <Download size={14} />} {formatBytes(st?.missing_bytes ?? 0)}
          </button>
        </div>
      )}
      {!on && installed && (
        <div className="field-row">
          <span className="muted">Gemma 4 is still on this computer.</span>
          <button className="btn" onClick={remove}>
            <Trash2 size={14} /> Delete
          </button>
        </div>
      )}
    </>
  );
}
