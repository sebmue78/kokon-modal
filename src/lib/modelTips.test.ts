import { describe, expect, it } from "vitest";
import { CATALOG_MODELS } from "./models";
import { MODEL_FACTS, QWEN, TASK_GUIDES, TIP_MODELS, TIP_TASKS, canDo, currentNote, tipModelId, tipName } from "./modelTips";

// What each profile can do in Kokon Modal (qls-core `ProfileCapabilities`): text to image, whole-photo
// edits, references, painted areas, Expand.
const CAN: Record<string, string> = {
  [QWEN]: "new edit combine paint expand",
  "qwen-image-2.1-turbo-f16": "new edit combine paint expand",
  "qwen-image-2.1-omni": "new edit combine paint expand",
  "flux-3-image-klein": "new edit combine paint expand",
  "ideogram-4.6-dev": "new edit combine paint expand",
  "fibo-2.0-dev": "new edit combine paint expand",
  "fibo-2.0-edit-turbo": "edit combine paint expand",
  "krea-2-turbo": "new paint expand",
  "moss-image-sft": "new paint expand",
  "juggernaut-moss-turbo": "new paint expand",
  "moss-frame": "new paint expand",
  "sensenova-u1.6": "new",
  "minimax-h3-image": "new",
};

describe("model tips", () => {
  it("mention every model in every task, as a pick when it can do it and as can't otherwise", () => {
    expect(Object.keys(CAN).sort()).toEqual([...TIP_MODELS].sort());
    for (const task of TIP_TASKS) {
      const g = TASK_GUIDES[task];
      const picks = g.picks.map((p) => p.id);
      expect(new Set(picks).size, task).toBe(picks.length);
      for (const id of TIP_MODELS) {
        const can = CAN[id].split(" ").includes(task);
        expect(picks.includes(id), `${task}: ${id}`).toBe(can);
        expect(g.cannot.includes(id), `${task}: ${id}`).toBe(!can);
      }
      expect(g.picks.length).toBeGreaterThanOrEqual(3);
    }
  });

  it("know every model's name and facts", () => {
    for (const id of TIP_MODELS) {
      expect(MODEL_FACTS[id], id).toBeTruthy();
      if (id !== QWEN) expect(CATALOG_MODELS[id], id).toBeTruthy();
      expect(tipName(id)).not.toBe(id);
    }
  });

  it("keep the texts short enough for a card", () => {
    for (const task of TIP_TASKS)
      for (const p of TASK_GUIDES[task].picks) {
        expect(p.tag.split(" ").length, p.tag).toBeLessThanOrEqual(4);
        expect(p.good.length, p.good).toBeLessThanOrEqual(220);
        expect(p.watch.length, p.watch).toBeLessThanOrEqual(320);
        expect(p.from.length).toBeGreaterThan(0);
      }
  });

  it("say what the model in use can do", () => {
    expect(tipModelId("qwen-image-2.1-user")).toBe(QWEN);
    expect(canDo("edit", "qwen-image-2.1-user")).toBe(true);
    expect(canDo("edit", "krea-2-turbo")).toBe(false);
    expect(currentNote("edit", "krea-2-turbo")).toBe("Krea 2 Turbo, the model in use, can't do this.");
    expect(currentNote("new", QWEN)).toBeNull();
    expect(currentNote("new", "moss-frame")).toBe("In use: Moss-Frame (fastest).");
    expect(currentNote("new", undefined)).toBeNull();
  });
});
