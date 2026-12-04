import { describe, expect, it, vi } from "vite-plus/test";
import type { Preflight } from "#lib/bindings/Preflight.js";
import type { JobSummary } from "#lib/bindings/gcode/JobSummary.js";
import { Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { emptyDocument } from "#lib/document/model.js";
import { JobSetup, startJobHint } from "#lib/gcode/job-setup.svelte.js";
import { fakeAdapter, progress } from "#lib/machine/job-fixtures.js";
import { MachineJob } from "#lib/machine/job.svelte.js";
import { PreflightPrefs } from "#lib/machine/preflight.svelte.js";
import { JobStrip, NARROW_WINDOW } from "./job-strip.svelte.js";
import { Workspace } from "./workspace.svelte.js";

const pass = {
  id: "machineReady",
  level: "pass",
  title: "Machine idle",
  detail: null,
} as const;
const warn = {
  id: "bounds",
  level: "warn",
  title: "Job leaves the bed",
  detail: "By 5 mm.",
} as const;
const summary: JobSummary = {
  bounds: { min: { x: 10, y: 10 }, max: { x: 50, y: 30 } },
  insideBed: true,
  warning: null,
  lines: 12,
  cutLength: 120,
  travelLength: 14,
  constantPowerLayers: [],
  constantPowerLine: null,
  unknownBounds: null,
  startRelative: null,
};
const withWarning: Preflight = { checks: [pass, warn] };

/** A window: its workspace, the machine's job, the job dialog over it, and the strip. */
function setup() {
  const workspace = new Workspace();
  const { adapter, emit } = fakeAdapter();
  const job = new MachineJob(adapter, new Lifecycle());
  const prefs = new PreflightPrefs();
  prefs.askFramed = false;
  const dialog = new JobSetup({
    adapter: {
      available: true,
      summary: vi.fn(async (): Promise<JobSummary> => summary),
      export: vi.fn(async () => null),
    },
    run: (request) => job.runDocument(request),
    preflight: (request) => job.preflight(request),
    checks: async () => ({ checks: [pass] }),
    prefs,
    frame: (request) => job.frame(request),
    runError: () => job.error,
    jobActive: () => job.active,
    lifecycle: new Lifecycle(),
    document: () => emptyDocument(),
    profile: () => null,
    saveProfile: async () => true,
    connected: () => true,
    position: () => null,
    name: () => "Coaster",
  });
  let width = 1600;
  const strip = new JobStrip({ workspace, job, width: () => width });
  const stopFollowing = workspace.followJobStarts(job);
  void job.start();
  return {
    workspace,
    adapter,
    emit,
    job,
    dialog,
    strip,
    stopFollowing,
    resize: (next: number) => (width = next),
  };
}

describe("switching to Machine when a job starts", () => {
  for (const from of ["prepare", "preview"] as const) {
    it(`a design run from the job dialog switches from ${from}`, async () => {
      const { workspace, dialog } = setup();
      workspace.show(from);
      dialog.open("run");
      await dialog.confirm();
      expect(dialog.mode).toBeNull();
      expect(workspace.mode).toBe("machine");
    });
  }

  it("Run from Preview, already placed, switches", async () => {
    const { workspace, dialog } = setup();
    workspace.show("preview");
    await dialog.startJob({ placed: true });
    expect(dialog.mode).toBeNull();
    expect(workspace.mode).toBe("machine");
  });

  it("a design run from its checklist switches once confirmed, not before", async () => {
    const { workspace, dialog, adapter } = setup();
    adapter.preflight.mockResolvedValueOnce(withWarning);
    workspace.show("preview");
    dialog.open("run");
    await dialog.confirm();
    expect(dialog.checklist).not.toBeNull();
    expect(workspace.mode).toBe("preview");
    await dialog.confirm();
    expect(workspace.mode).toBe("machine");
  });

  it("a cancelled dialog or checklist, or a refused design run, doesn't switch", async () => {
    const { workspace, dialog, adapter } = setup();
    dialog.open("run");
    dialog.close();

    adapter.preflight.mockResolvedValueOnce(withWarning);
    dialog.open("run");
    await dialog.confirm();
    dialog.close();

    adapter.runDocument.mockRejectedValueOnce(new Error("A job is already running."));
    dialog.open("run");
    await dialog.confirm();
    expect(dialog.error).toBe("A job is already running.");
    expect(workspace.mode).toBe("prepare");
  });

  it("a file run switches, started directly or from its checklist", async () => {
    const { workspace, job, adapter } = setup();
    await job.runFile();
    expect(workspace.mode).toBe("machine");

    workspace.show("prepare");
    adapter.pickFile.mockResolvedValueOnce({
      name: "logo.nc",
      preflight: withWarning,
      frameRefusal: null,
    });
    await job.runFile();
    expect(workspace.mode).toBe("prepare");
    await job.startFile();
    expect(workspace.mode).toBe("machine");
  });

  it("a cancelled or refused file run doesn't switch", async () => {
    const { workspace, job, adapter } = setup();
    adapter.pickFile.mockResolvedValueOnce(null);
    await job.runFile();
    adapter.pickFile.mockResolvedValueOnce({
      name: "logo.nc",
      preflight: withWarning,
      frameRefusal: null,
    });
    await job.runFile();
    job.cancelFile();
    adapter.runFile.mockRejectedValueOnce(new Error("Not connected."));
    await job.runFile();
    expect(workspace.mode).toBe("prepare");
  });

  it("framing the design or a file doesn't switch", async () => {
    const { workspace, dialog, job, adapter } = setup();
    expect(await dialog.frame()).toBe(true);
    adapter.pickFile.mockResolvedValueOnce({
      name: "logo.nc",
      preflight: withWarning,
      frameRefusal: null,
    });
    await job.runFile();
    expect(await job.frameFile("box")).toBe(true);
    expect(workspace.mode).toBe("prepare");
  });

  it("a job finishing, stopping or failing doesn't switch", async () => {
    const { workspace, emit } = setup();
    for (const state of [
      { state: "finished" },
      { state: "stopped", warning: null },
      { state: "failed", reason: "Alarm 1" },
    ] as const) {
      emit(progress({ state: "running" }));
      workspace.show("prepare");
      emit(progress(state, 40));
      expect(workspace.mode, state.state).toBe("prepare");
    }
  });

  it("stops switching after the cleanup", async () => {
    const { workspace, job, stopFollowing } = setup();
    stopFollowing();
    await job.runFile();
    expect(workspace.mode).toBe("prepare");
  });
});

describe("the job strip and the Machine tab's dot", () => {
  it("show only while a job is active outside Machine", async () => {
    const { workspace, emit, strip } = setup();
    expect(strip.visible).toBe(false);
    expect(strip.dot).toBe(false);

    emit(progress({ state: "running" }, 10, 40));
    expect(strip.visible).toBe(true);
    expect(strip.dot).toBe(true);
    expect(strip.name).toBe("sample-job.gc");
    expect(strip.percent).toBe(25);

    workspace.show("machine");
    expect(strip.visible).toBe(false);
    expect(strip.dot).toBe(false);

    workspace.show("preview");
    expect(strip.visible).toBe(true);
    emit(progress({ state: "paused" }, 20, 40));
    expect(strip.visible).toBe(true);

    emit(progress({ state: "finished" }, 40, 40));
    expect(strip.visible).toBe(false);
    expect(strip.dot).toBe(false);
  });

  it("show a frame too, named Frame, with no time left", async () => {
    const { dialog, emit, strip, workspace } = setup();
    await dialog.frame();
    emit({ ...progress({ state: "running" }, 2, 8), name: "Frame" });
    expect(workspace.mode).toBe("prepare");
    expect(strip.visible).toBe(true);
    expect(strip.dot).toBe(true);
    expect(strip.name).toBe("Frame");
    expect(strip.remaining).toBeNull();
  });

  it("shows the time left for a design run, unless the window is narrow", async () => {
    const { dialog, emit, strip, workspace, resize, job } = setup();
    dialog.open("run");
    await dialog.confirm();
    workspace.show("prepare");
    emit({ ...progress({ state: "running" }, 0, 9), name: "Coaster" });
    expect(strip.remaining).toBe(job.run?.remaining);
    expect(strip.remaining).toBeGreaterThan(0);

    resize(NARROW_WINDOW - 1);
    expect(strip.narrow).toBe(true);
    expect(strip.remaining).toBeNull();
    resize(NARROW_WINDOW);
    expect(strip.remaining).not.toBeNull();
  });

  it("has no time left for a file run", async () => {
    const { job, emit, strip, workspace } = setup();
    await job.runFile();
    workspace.show("prepare");
    emit(progress({ state: "running" }, 5, 40));
    expect(strip.remaining).toBeNull();
  });

  it("opens Machine when clicked", () => {
    const { workspace, strip } = setup();
    workspace.show("preview");
    strip.open();
    expect(workspace.mode).toBe("machine");
  });
});

describe("Start job's hint", () => {
  it("names the running job", () => {
    const { job, emit } = setup();
    expect(startJobHint(job)).toBe("Connect a machine, with no job running, to start a job");
    emit({ ...progress({ state: "running" }), name: "Coaster" });
    expect(startJobHint(job)).toBe("A job is running (Coaster)");
    emit({ ...progress({ state: "running" }), name: "Frame" });
    expect(startJobHint(job)).toBe("A job is running (Frame)");
  });
});
