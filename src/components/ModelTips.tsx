// Fork: which model to pick for what (lib/modelTips.ts). A card over the composer's buttons after a
// short hover (or on keyboard focus) with the top picks, and an overlay comparing every model for a
// task, with a button to switch to one or download it.
import { AlertTriangle, ArrowRight, Check, Compass, ExternalLink, ThumbsUp, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { MODEL_FACTS, SOURCE_LABEL, SOURCES, TASK_GUIDES, TIP_TASKS, currentNote, tipModelId, tipName, type Pick, type TipTask } from "../lib/modelTips";
import { native } from "../lib/native";
import { isNarrow } from "../lib/platform";
import { closeModelTipsPanel, openModelTips, setState, toastError, useStore } from "../lib/store";
import { chooseModel } from "./ModelPicker";

const OPEN_DELAY = 450;
const CLOSE_DELAY = 220;

/** Shows the task's model tips over `children` after a short hover, or when it gets keyboard focus.
 * `what` is the button's own explanation (its tooltip before), shown first; `end` opens the card
 * towards the left, for buttons at the right edge. */
export function TipHover({ task, what, end, right, children }: { task: TipTask; what?: string; end?: boolean; right?: boolean; children: ReactNode }) {
  const on = useStore((s) => s.modelTips);
  const [open, setOpen] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);
  // On a phone there is no hover: the overlay stays one tap away in Settings and the model menu.
  if (!on || isNarrow()) return <>{children}</>;
  const later = (v: boolean, ms: number) => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setOpen(v), ms);
  };
  return (
    <span
      className="tip-anchor"
      onMouseEnter={() => later(true, OPEN_DELAY)}
      onMouseLeave={() => later(false, CLOSE_DELAY)}
      onFocus={(e) => (e.target as HTMLElement).matches(":focus-visible") && later(true, 0)}
      onBlur={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && later(false, 0)}
      onClick={() => later(false, 0)}
    >
      {children}
      {open && <TipCard task={task} what={what} place={right ? "right" : end ? "end" : ""} onLeave={() => setOpen(false)} />}
    </span>
  );
}

function TipCard({ task, what, place, onLeave }: { task: TipTask; what?: string; place: string; onLeave: () => void }) {
  return (
    <div className={`tip-card ${place}`} role="tooltip" onClick={(e) => e.stopPropagation()}>
      <TipContent task={task} what={what} count={3} onOpen={onLeave} />
    </div>
  );
}

/** The card's content: the task's best picks, a note on the model in use, the link to the overlay. */
function TipContent({ task, what, count, onOpen }: { task: TipTask; what?: string; count: number; onOpen?: () => void }) {
  const g = TASK_GUIDES[task];
  const active = useStore((s) => s.status?.profile.id);
  const note = currentNote(task, active);
  return (
    <>
      {what && <p className="tip-what">{what}</p>}
      <div className="tip-title">
        <Compass size={14} /> {g.title}
      </div>
      <ul className="tip-picks">
        {g.picks.slice(0, count).map((p) => (
          <li key={p.id}>
            <span className="tip-name">{tipName(p.id)}</span>
            <span className="tip-tag">{p.tag}</span>
            <span className="tip-good">{firstSentence(p.good)}</span>
          </li>
        ))}
      </ul>
      {note && <p className="tip-note">{note}</p>}
      <button
        className="tip-more"
        onClick={() => {
          onOpen?.();
          openModelTips(task);
        }}
      >
        Compare all {g.picks.length + g.cannot.length} models <ArrowRight size={13} />
      </button>
    </>
  );
}

/** On the empty stage (a new image): the tips for new images as a card of their own, closed with
 * its X until model tips are turned on again in Settings. */
export function NewImageTips() {
  const on = useStore((s) => s.modelTips);
  const closed = useStore((s) => s.modelTipsPanelClosed);
  if (!on || closed || isNarrow()) return null;
  return (
    <aside className="stage-tips" aria-label="Which model for a new image?">
      <button className="icon-btn stage-tips-x" onClick={closeModelTipsPanel} aria-label="Close the model tips" title="Close (turn them on again in Settings → General)">
        <X size={15} />
      </button>
      <TipContent task="new" count={4} />
    </aside>
  );
}

const firstSentence = (s: string) => {
  const i = s.indexOf(". ");
  return i < 0 ? s : s.slice(0, i + 1);
};

/** The overlay: every model for a task, best first, then the ones that can't do it. */
export function ModelTips() {
  const task = useStore((s) => s.modelTipsTask);
  const close = () => setState({ overlay: null });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const g = TASK_GUIDES[task];
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    body.current?.scrollTo({ top: 0 });
  }, [task]);

  return (
    <div className="modal-scrim" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="tips model-tips" role="dialog" aria-label="Which model?">
        <div className="tips-head">
          <Compass size={20} />
          <h1>{g.title}</h1>
          <span className="spacer" />
          <button className="icon-btn" onClick={close} aria-label="Close">
            <X size={18} />
          </button>
        </div>
        <div className="seg tips-tabs" role="tablist">
          {TIP_TASKS.map((t) => (
            <button key={t} className={t === task ? "on" : ""} role="tab" aria-selected={t === task} onClick={() => setState({ modelTipsTask: t })}>
              {TASK_GUIDES[t].label}
            </button>
          ))}
        </div>
        <p className="tips-lead">{g.lead}</p>
        <div className="tips-body" ref={body}>
          {g.picks.map((p, i) => (
            <PickCard key={p.id} pick={p} rank={i + 1} />
          ))}
          <section className="tips-rule">
            <h2>Can't do this</h2>
            <p className="tips-why">
              {g.cannot.map(tipName).join(", ")}. {g.cannotNote}
            </p>
          </section>
          {g.hint && (
            <section className="tips-rule">
              <h2>Tip</h2>
              <p className="tips-why">{g.hint}</p>
            </section>
          )}
          <section className="tips-rule">
            <h2>Where this comes from</h2>
            <p className="tips-why">
              Kokon Modal's own tests on an RTX 3090, the makers' model cards and reports, and early user reports. Open models are new and change quickly: when it matters, try two of them on your own image.
            </p>
            <ul className="mt-sources">
              {SOURCES.map((s) => (
                <li key={s.url}>
                  <button className="link" onClick={() => native.openLink(s.url).catch(toastError)}>
                    {s.label} <ExternalLink size={11} />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </div>
      </div>
    </div>
  );
}

function PickCard({ pick, rank }: { pick: Pick; rank: number }) {
  const profiles = useStore((s) => s.status?.profiles);
  const active = useStore((s) => s.status?.profile.id);
  const busy = useStore((s) => Object.values(s.jobs).some((j) => !["done", "failed", "cancelled"].includes(j.status)));
  const [switching, setSwitching] = useState(false);
  const f = MODEL_FACTS[pick.id];
  // The user's own Qwen files stand in for Qwen-Image 2.1 when they are what is set up.
  const profile = profiles?.find((p) => p.id === pick.id) ?? profiles?.find((p) => tipModelId(p.id) === pick.id);
  const inUse = !!active && tipModelId(active) === pick.id;
  return (
    <section className={`tips-rule mt-pick ${inUse ? "in-use" : ""}`}>
      <h2>
        <span className="tips-num">{String(rank).padStart(2, "0")}</span>
        {tipName(pick.id)}
        <span className="tip-tag">{pick.tag}</span>
        <span className="spacer" />
        {inUse ? (
          <span className="mt-inuse">
            <Check size={13} /> In use
          </span>
        ) : profile ? (
          <button className="btn mt-use" disabled={busy || switching} title={busy ? "Wait for the current images to finish" : undefined} onClick={() => chooseModel(profile.id, setSwitching)}>
            {profile.installed ? "Use" : "Download…"}
          </button>
        ) : null}
      </h2>
      <p className="mt-line good">
        <ThumbsUp size={13} /> {pick.good}
      </p>
      <p className="mt-line watch">
        <AlertTriangle size={13} /> {pick.watch}
      </p>
      <p className="mt-facts">
        {f.speed} · {f.download} · {f.licence}
        {f.commercial === "yes" ? " (commercial use allowed)" : f.commercial === "no" ? " (non-commercial)" : ""}
        <span className="mt-from"> · From {pick.from.map((s) => SOURCE_LABEL[s]).join(", ")}</span>
      </p>
    </section>
  );
}
