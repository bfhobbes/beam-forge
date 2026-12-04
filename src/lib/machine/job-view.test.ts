import { describe, expect, it } from "vite-plus/test";
import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { JobState } from "#lib/bindings/JobState.js";
import { FRAME_JOB, jobViewLabel } from "./job-view.js";

const progress = (name: string, state: JobState): JobProgress => ({
  name,
  state,
  acknowledged: 0,
  total: 10,
  elapsedMs: 0,
});

describe("jobViewLabel", () => {
  it("labels a running file or frame over the read-only design", () => {
    expect(jobViewLabel(progress("logo.gcode", { state: "running" }), false)).toBe(
      "Running logo.gcode: no toolpath view for GCode files",
    );
    expect(jobViewLabel(progress(FRAME_JOB, { state: "paused" }), false)).toBe("Framing");
  });

  it("says nothing for a followed design run, no job, or a job that ended", () => {
    expect(jobViewLabel(progress("Tag", { state: "running" }), true)).toBeNull();
    expect(jobViewLabel(null, false)).toBeNull();
    expect(jobViewLabel(progress("logo.gcode", { state: "finished" }), false)).toBeNull();
  });
});
