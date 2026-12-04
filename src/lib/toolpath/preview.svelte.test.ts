import { describe, expect, it } from "vite-plus/test";
import type { Toolpath } from "#lib/bindings/gcode/Toolpath.js";
import { emptyDocument } from "#lib/document/model.js";
import { DEFAULT_PLACEMENT } from "#lib/gcode/job-setup.svelte.js";
import { PREVIEW_NO_TOOLPATH, previewToolpath, type ToolpathAdapter } from "./adapter.js";
import { DesignRun } from "#lib/machine/run.svelte.js";
import { ToolpathPreview } from "./preview.svelte.js";
import { atFeedRate } from "./fixtures.js";

/** 10 mm at 600 mm/min: one second. */
const oneSecond = (layerId = "a"): Toolpath =>
  atFeedRate(
    {
      start: { x: 0, y: 0 },
      layers: [
        {
          layerId,
          airAssist: false,
          moves: [{ kind: "cut", to: { x: 10, y: 0 }, power: 50, speed: 600 }],
        },
      ],
    },
    6000,
  );

function preview(adapter: ToolpathAdapter) {
  const requests: unknown[] = [];
  const store = new ToolpathPreview({
    adapter,
    request: () => {
      const request = {
        document: emptyDocument(),
        profile: null,
        placement: DEFAULT_PLACEMENT,
      };
      requests.push(request);
      return request;
    },
  });
  return { store, requests };
}

const fixed = (toolpath: Toolpath): ToolpathAdapter => ({
  available: true,
  toolpath: async () => toolpath,
});

describe("toolpath preview", () => {
  it("plans the job and shows it finished", async () => {
    const { store, requests } = preview(fixed(oneSecond()));
    await store.refresh();
    expect(requests).toHaveLength(1);
    expect(store.problem).toBe("");
    expect(store.duration).toBeCloseTo(1);
    expect(store.atEnd).toBe(true);
    expect(store.progress?.completed).toBe(1);
  });

  it("plays from the start at the chosen speed and stops at the end", async () => {
    const { store } = preview(fixed(oneSecond()));
    await store.refresh();
    store.playPause();
    expect(store.playing).toBe(true);
    expect(store.time).toBe(0);
    store.setSpeed(2);
    store.tick(250);
    expect(store.time).toBeCloseTo(0.5);
    expect(store.progress?.head.x).toBeCloseTo(5);
    store.playPause();
    store.tick(250);
    expect(store.time).toBeCloseTo(0.5);
    store.playPause();
    store.tick(10_000);
    expect(store.atEnd).toBe(true);
    expect(store.playing).toBe(false);
  });

  it("scrubbing pauses and clamps to the job", async () => {
    const { store } = preview(fixed(oneSecond()));
    await store.refresh();
    store.playPause();
    store.scrub(5);
    expect(store.playing).toBe(false);
    expect(store.time).toBeCloseTo(1);
    store.scrub(-1);
    expect(store.time).toBe(0);
  });

  it("keeps the newest plan when refreshes overlap", async () => {
    const resolvers: ((toolpath: Toolpath) => void)[] = [];
    const { store } = preview({
      available: true,
      toolpath: () => new Promise((resolve) => resolvers.push(resolve)),
    });
    const older = store.refresh();
    const newer = store.refresh();
    resolvers[1]!(oneSecond("new"));
    resolvers[0]!(oneSecond("old"));
    await Promise.all([older, newer]);
    expect(store.timeline?.layers[0]?.layerId).toBe("new");
    expect(store.loading).toBe(false);
  });

  it("says why there's nothing to show", async () => {
    const { store } = preview(previewToolpath);
    expect(store.available).toBe(false);
    await store.refresh();
    expect(store.toolpath).toBeNull();
    expect(store.problem).toBe(PREVIEW_NO_TOOLPATH);
  });

  it("plays the design back while a design run advances, sharing nothing", async () => {
    const { store, requests } = preview(fixed(oneSecond("design")));
    await store.refresh();
    const run = new DesignRun({
      name: "Job",
      toolpath: oneSecond("job"),
      moveLines: [3],
      placement: { mirrorWidth: null, mirrorHeight: null, offset: { x: 0, y: 0 } },
    });
    store.playPause();
    store.tick(250);

    // The job moves on; the preview's playhead and plan don't.
    run.onProgress({
      name: "Job",
      state: { state: "running" },
      acknowledged: 3,
      total: 4,
      elapsedMs: 0,
    });
    run.onStatus({
      state: { name: "run" },
      machinePosition: { x: 8, y: 0, z: 0 },
      workPosition: { x: 8, y: 0, z: 0 },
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
    expect(run.point.head).toEqual({ x: 8, y: 0 });
    expect(store.playing).toBe(true);
    expect(store.progress?.head.x).toBeCloseTo(2.5);
    expect(store.timeline?.layers[0]?.layerId).toBe("design");

    // Playback carries on, and re-planning the design leaves the run alone.
    store.tick(250);
    expect(store.progress?.head.x).toBeCloseTo(5);
    await store.refresh();
    expect(requests).toHaveLength(2);
    expect(run.timeline.layers[0]?.layerId).toBe("job");
    expect(run.point.head).toEqual({ x: 8, y: 0 });
  });

  it("pausing stops playback where it is", async () => {
    const { store } = preview(fixed(oneSecond()));
    await store.refresh();
    store.playPause();
    store.tick(250);
    store.pause();
    store.tick(250);
    expect(store.playing).toBe(false);
    expect(store.time).toBeCloseTo(0.25);
  });
});
