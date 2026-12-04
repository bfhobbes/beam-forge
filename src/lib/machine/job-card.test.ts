import { afterEach, describe, expect, it } from "vite-plus/test";
import { render } from "svelte/server";
import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { JobState } from "#lib/bindings/JobState.js";
import { atFeedRate } from "#lib/toolpath/fixtures.js";
import JobCard from "./JobCard.svelte";
import { machineJob } from "./job.svelte.js";
import { DesignRun } from "./run.svelte.js";

const progress = (state: JobState, extra: Partial<JobProgress> = {}): JobProgress => ({
  name: "Tag",
  state,
  acknowledged: 3,
  total: 6,
  elapsedMs: 4_000,
  ...extra,
});

function designRun(): DesignRun {
  return new DesignRun({
    name: "Tag",
    toolpath: atFeedRate({
      start: { x: 0, y: 0 },
      layers: [
        {
          layerId: "layer-1",
          airAssist: false,
          moves: [{ kind: "cut", to: { x: 10, y: 0 }, power: 50, speed: 600 }],
        },
      ],
    }),
    moveLines: [3],
    placement: { mirrorWidth: null, mirrorHeight: null, offset: { x: 0, y: 0 } },
  });
}

afterEach(() => {
  machineJob.progress = null;
  machineJob.run = null;
});

describe("JobCard", () => {
  it("says there is no job, and where to start one", () => {
    const { body } = render(JobCard);
    expect(body).toContain("No job");
    expect(body).toContain("Run from Preview, or Run file…");
    expect(body).toContain("Keep this computer awake");
    expect(body).not.toContain("Start job");
    expect(body).not.toMatch(/>\s*Frame\s*</);
  });

  it("shows progress, the layer, overrides, Pause and Stop while running", () => {
    machineJob.progress = progress({ state: "running" });
    machineJob.run = designRun();
    const { body } = render(JobCard);
    expect(body).toContain("Running");
    expect(body).toContain('role="progressbar"');
    expect(body).toContain("3 / 6 lines");
    expect(body).toContain("50%");
    expect(body).toContain("0:04 elapsed");
    expect(body).toContain("left");
    expect(body).toContain("Layer");
    expect(body).toContain('aria-label="Overrides"');
    expect(body).toContain("Pause");
    expect(body).toContain("Stop");
  });

  it("offers Resume while paused", () => {
    machineJob.progress = progress({ state: "paused" });
    const { body } = render(JobCard);
    expect(body).toContain("Resume");
    expect(body).not.toContain("Pause</");
  });

  it("asks to continue or abort after a rejected line", () => {
    machineJob.progress = progress({
      state: "rejected",
      line: 5,
      command: "G5",
      message: "Unsupported command",
    });
    const { body } = render(JobCard);
    expect(body).toContain("The machine rejected line 5");
    expect(body).toContain("Continue");
    expect(body).toContain("Abort");
  });

  it("shows the outcome against the estimate once a design run ends", () => {
    const run = designRun();
    machineJob.run = run;
    const finished = progress({ state: "finished" }, { acknowledged: 6, elapsedMs: 2_000 });
    run.onProgress(finished);
    machineJob.progress = finished;
    const { body } = render(JobCard);
    expect(body).toContain("Finished in");
    expect(body).toContain("estimated 0:01");
    expect(body).not.toContain('aria-label="Overrides"');
  });

  it("shows the note a finished job carries, and why a job failed", () => {
    machineJob.progress = progress(
      { state: "finished" },
      { name: "cut.gcode", note: "Didn't move to the park position: home the machine first." },
    );
    let { body } = render(JobCard);
    expect(body).toContain("Finished");
    expect(body).toContain("home the machine first");

    machineJob.progress = progress({ state: "failed", reason: "Alarm 1: hard limit" });
    ({ body } = render(JobCard));
    expect(body).toContain("Alarm 1: hard limit");
  });
});
