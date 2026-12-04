import { describe, expect, it } from "vite-plus/test";
import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { MachineStatus } from "#lib/bindings/MachineStatus.js";
import type { RunPlan } from "#lib/bindings/gcode/RunPlan.js";
import { MISSING_LAYER_COLOR } from "#lib/canvas/scene.js";
import { DesignRun } from "#lib/machine/run.svelte.js";
import { atFeedRate } from "./fixtures.js";
import { jobDrawing } from "./job-drawing.js";

/** Two layers: a 10 mm cut on "cut", then a 10 mm cut on "gone"; G1 on lines 3 and 4. */
function plan(): RunPlan {
  return {
    name: "Tag",
    toolpath: atFeedRate({
      start: { x: 0, y: 0 },
      layers: [
        {
          layerId: "cut",
          airAssist: false,
          moves: [{ kind: "cut", to: { x: 10, y: 0 }, power: 50, speed: 600 }],
        },
        {
          layerId: "gone",
          airAssist: false,
          moves: [{ kind: "cut", to: { x: 10, y: 10 }, power: 50, speed: 600 }],
        },
      ],
    }),
    moveLines: [3, 4],
    placement: { mirrorWidth: null, mirrorHeight: null, offset: { x: 0, y: 0 } },
  };
}

const at = (x: number, y: number): MachineStatus => ({
  state: { name: "run" },
  machinePosition: { x, y, z: 0 },
  workPosition: { x, y, z: 0 },
  workOffset: { x: 0, y: 0, z: 0 },
  feed: 600,
  spindle: 500,
  overrides: { feed: 100, rapid: 100, spindle: 100 },
  buffer: null,
  pins: {
    limitX: false,
    limitY: false,
    limitZ: false,
    probe: false,
    door: false,
    hold: false,
    softReset: false,
    cycleStart: false,
  },
  accessories: null,
  line: null,
});

const running = (acknowledged: number): JobProgress => ({
  name: "Tag",
  state: { state: "running" },
  acknowledged,
  total: 6,
  elapsedMs: 0,
});

describe("jobDrawing", () => {
  it("draws a design run's done moves and the reported head, in its layers' colours", () => {
    const run = new DesignRun(plan());
    const layers = [{ id: "cut", color: "#ff0000" }];

    let drawing = jobDrawing(run, layers);
    expect(drawing.timeline).toBe(run.timeline);
    expect(drawing.colors).toEqual(["#ff0000", MISSING_LAYER_COLOR]);
    expect(drawing.progress.completed).toBe(0);

    // Both lines sent; the head is partway along the second move.
    run.onProgress(running(4));
    run.onStatus(at(10, 4));
    drawing = jobDrawing(run, layers);
    expect(drawing.progress.completed).toBe(1);
    expect(drawing.progress.head).toEqual({ x: 10, y: 4 });
    expect(drawing.progress.layer).toBe(1);

    // Finished: everything done, the head at the end of the path.
    run.onProgress({ ...running(6), state: { state: "finished" } });
    drawing = jobDrawing(run, layers);
    expect(drawing.progress.completed).toBe(2);
    expect(drawing.progress.head).toEqual({ x: 10, y: 10 });
  });
});
