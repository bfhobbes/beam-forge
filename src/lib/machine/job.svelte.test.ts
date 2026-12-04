import { describe, expect, it, vi } from "vite-plus/test";
import { ActionRegistry } from "#lib/actions/registry.svelte.js";
import type { JobState } from "#lib/bindings/JobState.js";
import type { MachineStatus } from "#lib/bindings/MachineStatus.js";
import type { MachineProfile } from "#lib/bindings/MachineProfile.js";
import type { PickedFile } from "#lib/bindings/PickedFile.js";
import type { Preflight } from "#lib/bindings/Preflight.js";
import { Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { emptyDocument } from "#lib/document/model.js";
import { PREVIEW_UNAVAILABLE } from "./adapter.js";
import { registerJobActions } from "./job-actions.js";
import { previewJob, type DocumentJob } from "./job-adapter.js";
import { BUSY_REASON, formatElapsed, jobStateLabel, MachineJob } from "./job.svelte.js";
import { estimateError, formatError, outcomeNote } from "./run.svelte.js";
import { fakeAdapter, progress, squarePlan } from "./job-fixtures.js";

function status(x: number, y: number): MachineStatus {
  const position = { x, y, z: 0 };
  return {
    state: { name: "run" },
    machinePosition: position,
    workPosition: position,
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
  };
}

describe("MachineJob", () => {
  it("holds the lifecycle busy from the first progress until the job is done", async () => {
    const lifecycle = new Lifecycle();
    const { adapter, emit } = fakeAdapter();
    const job = new MachineJob(adapter, lifecycle);
    await job.start();
    expect(lifecycle.canClose).toBe(true);

    await job.runFile();
    emit(progress({ state: "running" }));
    expect(job.active).toBe(true);
    expect(lifecycle.busy).toEqual([BUSY_REASON]);
    emit(progress({ state: "paused" }, 10));
    emit(progress({ state: "running" }, 20));
    expect(lifecycle.busy).toEqual([BUSY_REASON]);
    expect(job.fraction).toBe(0.5);

    emit(progress({ state: "stopped", warning: null }, 25));
    expect(job.active).toBe(false);
    expect(lifecycle.canClose).toBe(true);
  });

  it("picks up a job already running when it starts", async () => {
    const lifecycle = new Lifecycle();
    const { adapter } = fakeAdapter(progress({ state: "running" }, 5));
    const job = new MachineJob(adapter, lifecycle);

    const stop = await job.start();

    expect(job.progress?.acknowledged).toBe(5);
    expect(lifecycle.busy).toEqual([BUSY_REASON]);
    stop();
    expect(lifecycle.canClose).toBe(true);
  });

  it("treats a rejected line as paused until continued or aborted", async () => {
    const { adapter, emit } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    await job.start();

    emit(
      progress({
        state: "rejected",
        line: 3,
        command: "G99",
        message: "GRBL error 20",
      }),
    );
    expect(job.paused).toBe(true);
    await job.resume();
    await job.stop();

    expect(adapter.resume).toHaveBeenCalledOnce();
    expect(adapter.stop).toHaveBeenCalledOnce();
  });

  it("keeps the last failed command's error until the next command", async () => {
    const { adapter } = fakeAdapter();
    adapter.runFile.mockRejectedValueOnce(new Error("A job is already running."));
    const job = new MachineJob(adapter, new Lifecycle());

    await job.runFile();
    expect(job.error).toBe("A job is already running.");
    await job.runFile();
    expect(job.error).toBe("");
  });

  describe("running a file", () => {
    const picked = (preflight: Preflight, frameRefusal: string | null = null): PickedFile => ({
      name: "logo.nc",
      preflight,
      frameRefusal,
    });
    const idle = {
      id: "machineReady",
      level: "pass",
      title: "Machine idle",
      detail: null,
    } as const;
    const bounds = {
      id: "bounds",
      level: "warn",
      title: "Job leaves the bed",
      detail: "The job goes up to 5 mm outside the 200 × 200 mm bed.",
    } as const;
    const profile = { name: "Phecda" } as MachineProfile;
    const options = (alwaysShow = false, askFramed = false) => ({
      profile: () => profile,
      prefs: { alwaysShow, askFramed },
    });

    it("starts with no checklist when every check passes", async () => {
      const { adapter } = fakeAdapter();
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options());

      await job.runFile();

      expect(adapter.pickFile).toHaveBeenCalledWith(profile);
      expect(adapter.runFile).toHaveBeenCalledWith(profile, []);
      expect(job.fileChecklist).toBeNull();
      expect(job.error).toBe("");
    });

    it("shows the checklist when everything passes but it is always shown", async () => {
      const { adapter } = fakeAdapter();
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options(true));

      await job.runFile();

      expect(job.fileChecklist?.name).toBe("sample-job.gc");
      expect(adapter.runFile).not.toHaveBeenCalled();
    });

    it("shows the checklist on a warning, and starting acknowledges it", async () => {
      const { adapter } = fakeAdapter();
      adapter.pickFile.mockResolvedValueOnce(picked({ checks: [idle, bounds] }));
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options());

      await job.runFile();
      expect(job.fileChecklist).toEqual({
        name: "logo.nc",
        items: [idle, bounds],
        frameRefusal: null,
        framed: false,
      });
      expect(adapter.runFile).not.toHaveBeenCalled();

      expect(await job.startFile()).toBe(true);
      expect(adapter.runFile).toHaveBeenCalledWith(profile, ["bounds"]);
      expect(job.fileChecklist).toBeNull();
    });

    it("asks whether the file was framed, and framing it answers", async () => {
      const { adapter } = fakeAdapter();
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options(false, true));

      // Every machine check passes, but the file wasn't framed.
      await job.runFile();
      const framing = job.fileChecklist?.items.find((item) => item.id === "framed");
      expect(framing?.level).toBe("warn");
      expect(framing?.title).toBe("Not framed");
      expect(adapter.runFile).not.toHaveBeenCalled();
      expect(job.canFrameFile).toBe(true);

      expect(await job.frameFile("rubberBand")).toBe(true);
      expect(adapter.frameFile).toHaveBeenCalledWith(profile, "rubberBand");
      expect(job.fileChecklist?.framed).toBe(true);
      expect(job.fileChecklist?.items.find((item) => item.id === "framed")).toEqual({
        id: "framed",
        level: "pass",
        title: "Framed since the last change",
        detail: null,
      });

      // Starting doesn't acknowledge the framing question to the machine.
      expect(await job.startFile()).toBe(true);
      expect(adapter.runFile).toHaveBeenCalledWith(profile, []);

      // Picking the file again asks again.
      await job.runFile();
      expect(job.fileChecklist?.framed).toBe(false);
      expect(job.fileChecklist?.items.find((item) => item.id === "framed")?.level).toBe("warn");
    });

    it("can't frame a file with unknown bounds, and says why a frame failed", async () => {
      const { adapter } = fakeAdapter();
      const reason = "Can't frame the file: it uses G92 (line 4), so where it goes isn't known.";
      adapter.pickFile.mockResolvedValueOnce(picked({ checks: [idle, bounds] }, reason));
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options());

      await job.runFile();
      expect(job.fileChecklist?.frameRefusal).toBe(reason);
      expect(job.canFrameFile).toBe(false);
      expect(await job.frameFile("box")).toBe(false);
      expect(adapter.frameFile).not.toHaveBeenCalled();

      adapter.pickFile.mockResolvedValueOnce(picked({ checks: [idle, bounds] }));
      await job.runFile();
      adapter.frameFile.mockRejectedValueOnce(new Error("A job is already running."));
      expect(await job.frameFile("box")).toBe(false);
      expect(job.error).toBe("A job is already running.");
      expect(job.fileChecklist?.framed).toBe(false);
    });

    it("won't start while a check blocks", async () => {
      const { adapter } = fakeAdapter();
      const alarm = {
        id: "machineReady",
        level: "block",
        title: "Machine in alarm",
        detail: "Home or unlock it first.",
      } as const;
      adapter.pickFile.mockResolvedValueOnce(picked({ checks: [alarm, bounds] }));
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options());

      await job.runFile();
      expect(await job.startFile()).toBe(false);

      expect(adapter.runFile).not.toHaveBeenCalled();
      expect(job.fileChecklist?.items[0]).toEqual(alarm);
    });

    it("leaves nothing running when cancelled", async () => {
      const lifecycle = new Lifecycle();
      const { adapter } = fakeAdapter();
      adapter.pickFile.mockResolvedValueOnce(picked({ checks: [idle, bounds] }));
      const job = new MachineJob(adapter, lifecycle, undefined, options());
      await job.start();

      await job.runFile();
      job.cancelFile();

      expect(job.fileChecklist).toBeNull();
      expect(await job.startFile()).toBe(false);
      expect(adapter.runFile).not.toHaveBeenCalled();
      expect(job.active).toBe(false);
      expect(lifecycle.canClose).toBe(true);
    });

    it("does nothing when the dialog is cancelled, and says why a pick or start failed", async () => {
      const { adapter } = fakeAdapter();
      const job = new MachineJob(adapter, new Lifecycle(), undefined, options());

      adapter.pickFile.mockResolvedValueOnce(null);
      await job.runFile();
      expect(adapter.runFile).not.toHaveBeenCalled();
      expect(job.error).toBe("");

      adapter.pickFile.mockRejectedValueOnce(new Error("A job is already running."));
      await job.runFile();
      expect(job.error).toBe("A job is already running.");

      adapter.pickFile.mockResolvedValueOnce(picked({ checks: [idle, bounds] }));
      adapter.runFile.mockRejectedValueOnce(
        new Error("logo.nc changed since it was checked. Run it again to check it."),
      );
      await job.runFile();
      expect(await job.startFile()).toBe(false);
      expect(job.error).toBe("logo.nc changed since it was checked. Run it again to check it.");
      expect(job.fileChecklist).toBeNull();
    });
  });

  it("says why in the browser preview", async () => {
    const job = new MachineJob(previewJob, new Lifecycle());
    await job.runFile();
    expect(job.error).toBe(PREVIEW_UNAVAILABLE);
    const request = {
      document: emptyDocument(),
      profile: null,
      placement: { startFrom: "absolute", anchor: "center" },
      shape: "box",
    } as const;
    expect(await job.frame(request)).toBe(false);
    expect(job.error).toBe(PREVIEW_UNAVAILABLE);
  });

  it("gets the pre-run checks, explaining a failure", async () => {
    const { adapter } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    const request = {
      document: emptyDocument(),
      profile: null,
      placement: { startFrom: "absolute", anchor: "center" },
      name: "Tag",
    } as const;
    expect((await job.preflight(request))?.checks[0]?.id).toBe("machineReady");
    adapter.preflight.mockRejectedValueOnce(new Error("Connect to the machine first."));
    expect(await job.preflight(request)).toBeNull();
    expect(job.error).toBe("Connect to the machine first.");
  });

  it("gets live checks without clearing the last command's error", async () => {
    const { adapter } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    adapter.runFile.mockRejectedValueOnce(new Error("A job is already running."));
    await job.runFile();
    const request = {
      document: emptyDocument(),
      profile: null,
      placement: { startFrom: "absolute", anchor: "center" },
      name: "Tag",
    } as const;
    expect((await job.checks(request)).checks[0]?.id).toBe("machineReady");
    expect(job.error).toBe("A job is already running.");
    adapter.preflight.mockRejectedValueOnce(new Error("Connect to the machine first."));
    await expect(job.checks(request)).rejects.toThrow("Connect to the machine first.");
    expect(job.error).toBe("A job is already running.");
  });

  it("stops for closing and says whether the machine confirmed it", async () => {
    const { adapter } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    expect(await job.stopForClose()).toBe(true);
    expect(adapter.stopAndWait).toHaveBeenCalledOnce();
    adapter.stopAndWait.mockRejectedValueOnce(
      new Error("The machine didn't confirm the stop. Check that the laser is off."),
    );
    expect(await job.stopForClose()).toBe(false);
    expect(job.error).toMatch(/didn't confirm the stop/);
  });

  it("frames through the job path and reports refusals", async () => {
    const { adapter } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    const request = {
      document: emptyDocument(),
      profile: null,
      placement: { startFrom: "currentPosition", anchor: "center" },
      shape: "rubberBand",
    } as const;

    expect(await job.frame(request)).toBe(true);
    expect(adapter.frame).toHaveBeenCalledWith(request);
    adapter.frame.mockRejectedValueOnce(new Error("A job is already running."));
    expect(await job.frame(request)).toBe(false);
    expect(job.error).toBe("A job is already running.");
  });

  it("follows a design run on its toolpath, and compares its time with the estimate", async () => {
    const { adapter, emit } = fakeAdapter();
    const log: string[] = [];
    const job = new MachineJob(adapter, new Lifecycle(), (note) => log.push(note));
    await job.start();
    const request = {
      document: emptyDocument(),
      profile: null,
      placement: { startFrom: "absolute", anchor: "center" },
      name: "Tag",
    } as const;

    // The first progress can arrive before the plan does.
    adapter.runDocument.mockImplementationOnce(async (started) => {
      emit({ ...progress({ state: "running" }, 0, 9), name: started.name });
      return squarePlan(started.name);
    });
    expect(await job.runDocument(request)).toBe(true);
    const run = job.run!;
    expect(run.name).toBe("Tag");
    expect(run.acknowledged).toBe(0);
    expect(run.estimate).toBeCloseTo(4 + Math.hypot(10, 10) / 100);

    // Lines are taken ahead of the head; the head says how far it got.
    emit({ ...progress({ state: "running" }, 7, 9), name: "Tag" });
    expect(run.completed).toBe(0);
    job.follow(status(20, 15));
    expect(run.completed).toBe(2);
    expect(run.head).toEqual({ x: 20, y: 15 });
    expect(run.layer).toBe(0);
    expect(run.remaining).toBeCloseTo(2.5);
    expect(run.point.head).toEqual({ x: 20, y: 15 });

    emit({ ...progress({ state: "finished" }, 9, 9), name: "Tag", elapsedMs: 5_000 });
    expect(run.completed).toBe(5);
    expect(run.outcome).toEqual({
      state: { state: "finished" },
      actualMs: 5_000,
      estimateMs: Math.round(run.estimate * 1000),
    });
    // 4.141 s estimated, 5 s taken: logged once, as 21% over.
    expect(log).toEqual(["Tag finished in 0:05, estimated 0:04 (+21%)"]);
    emit({ ...progress({ state: "finished" }, 9, 9), name: "Tag", elapsedMs: 5_000 });
    expect(log).toHaveLength(1);
    // The ended run stays, with its outcome, for Machine to show until the next job.
    expect(job.run).toBe(run);
    expect(job.active).toBe(false);
    expect(job.run?.outcome?.state).toEqual({ state: "finished" });

    // Another job ends the run.
    await job.runFile();
    expect(job.run).toBeNull();
  });

  it("compares a finished run's time with its estimate", () => {
    const outcome = (state: JobState, actualMs: number, estimateMs: number) => ({
      state,
      actualMs,
      estimateMs,
    });
    const finished = { state: "finished" } as const;
    expect(estimateError(outcome(finished, 110_000, 100_000))).toBeCloseTo(0.1);
    expect(estimateError(outcome(finished, 5_000, 0))).toBeNull();
    expect(formatError(0.004)).toBe("±0%");
    expect(formatError(-0.123)).toBe("−12%");
    expect(outcomeNote("Box", outcome(finished, 125_000, 120_000))).toBe(
      "Box finished in 2:05, estimated 2:00 (+4%)",
    );
    // A stopped run says nothing about the estimate.
    const stopped = { state: "stopped", warning: null } as const;
    expect(outcomeNote("Box", outcome(stopped, 60_000, 120_000))).toBeNull();
  });

  it("keeps override targets until the job ends", async () => {
    const { adapter, emit } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    await job.start();
    emit(progress({ state: "running" }));

    await job.setOverride("feed", 250);
    await job.setOverride("spindle", 42.4);
    expect(adapter.setOverride).toHaveBeenCalledWith("feed", 200);
    expect(adapter.setOverride).toHaveBeenCalledWith("spindle", 42);
    expect(job.overrideTargets).toEqual({ feed: 200, spindle: 42 });

    emit(progress({ state: "stopped", warning: null }));
    expect(job.overrideTargets).toEqual({});
  });

  it("has no fraction when the total is unknown", async () => {
    const { adapter, emit } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    await job.start();
    emit(progress({ state: "running" }, 5, null));
    expect(job.fraction).toBeNull();
  });
});

describe("onStarted", () => {
  const bounds = {
    id: "bounds",
    level: "warn",
    title: "Job leaves the bed",
    detail: "By 5 mm.",
  } as const;
  const idle = {
    id: "machineReady",
    level: "pass",
    title: "Machine idle",
    detail: null,
  } as const;
  const withWarning: PickedFile = {
    name: "logo.nc",
    preflight: { checks: [idle, bounds] },
    frameRefusal: null,
  };
  const frameRequest = {
    document: emptyDocument(),
    profile: null,
    placement: { startFrom: "absolute", anchor: "center" },
    shape: "box",
  } as const;
  const designJob: DocumentJob = {
    document: emptyDocument(),
    profile: null,
    placement: { startFrom: "absolute", anchor: "bottomLeft" },
    name: "Tag",
    acknowledged: [],
  };

  function setup() {
    const { adapter, emit } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    const started = vi.fn();
    const cleanup = job.onStarted(started);
    return { adapter, emit, job, started, cleanup };
  }

  it("fires when a design run starts, not when it is refused", async () => {
    const { adapter, job, started } = setup();
    expect(await job.runDocument(designJob)).toBe(true);
    expect(started).toHaveBeenCalledOnce();
    adapter.runDocument.mockRejectedValueOnce(new Error("A job is already running."));
    expect(await job.runDocument(designJob)).toBe(false);
    expect(started).toHaveBeenCalledOnce();
  });

  it("fires when a file starts directly or from its checklist", async () => {
    const { adapter, job, started } = setup();
    await job.runFile();
    expect(started).toHaveBeenCalledOnce();

    adapter.pickFile.mockResolvedValueOnce(withWarning);
    await job.runFile();
    expect(job.fileChecklist).not.toBeNull();
    expect(started).toHaveBeenCalledOnce();
    expect(await job.startFile()).toBe(true);
    expect(started).toHaveBeenCalledTimes(2);
  });

  it("doesn't fire for a cancelled pick or checklist, or a refused file", async () => {
    const { adapter, job, started } = setup();
    adapter.pickFile.mockResolvedValueOnce(null);
    await job.runFile();

    adapter.pickFile.mockResolvedValueOnce(withWarning);
    await job.runFile();
    job.cancelFile();

    adapter.pickFile.mockResolvedValueOnce(withWarning);
    adapter.runFile.mockRejectedValueOnce(new Error("Not connected."));
    await job.runFile();
    expect(await job.startFile()).toBe(false);

    adapter.runFile.mockRejectedValueOnce(new Error("Not connected."));
    await job.runFile();
    expect(started).not.toHaveBeenCalled();
  });

  it("doesn't fire for a frame or a file frame", async () => {
    const { adapter, job, started } = setup();
    expect(await job.frame(frameRequest)).toBe(true);
    adapter.pickFile.mockResolvedValueOnce(withWarning);
    await job.runFile();
    expect(await job.frameFile("box")).toBe(true);
    expect(started).not.toHaveBeenCalled();
  });

  it("doesn't fire as the job runs and ends, and stops after the cleanup", async () => {
    const { emit, job, started, cleanup } = setup();
    await job.start();
    emit(progress({ state: "running" }));
    emit(progress({ state: "paused" }, 10));
    emit(progress({ state: "finished" }, 40));
    expect(started).not.toHaveBeenCalled();
    cleanup();
    await job.runFile();
    expect(started).not.toHaveBeenCalled();
  });
});

describe("job actions", () => {
  it("enable run, pause, resume and stop to suit the job", async () => {
    const registry = new ActionRegistry({ storage: null });
    const { adapter, emit } = fakeAdapter();
    const job = new MachineJob(adapter, new Lifecycle());
    await job.start();
    let connected = false;
    registerJobActions(job, () => connected, registry);
    const enabled = (id: string) => registry.enabled(registry.get(id)!);

    expect(enabled("machine.run-file")).toBe(false);
    connected = true;
    expect(enabled("machine.run-file")).toBe(true);
    expect(enabled("machine.job.stop")).toBe(false);

    emit(progress({ state: "running" }));
    expect(enabled("machine.run-file")).toBe(false);
    expect(enabled("machine.job.pause")).toBe(true);
    expect(enabled("machine.job.resume")).toBe(false);
    expect(enabled("machine.job.stop")).toBe(true);

    emit(progress({ state: "paused" }));
    expect(enabled("machine.job.pause")).toBe(false);
    expect(enabled("machine.job.resume")).toBe(true);
    expect(registry.run("machine.job.resume")).toBe(true);
    expect(adapter.resume).toHaveBeenCalledOnce();

    emit(progress({ state: "stopping" }));
    expect(enabled("machine.job.stop")).toBe(false);
    emit(progress({ state: "finished" }, 40));
    expect(enabled("machine.run-file")).toBe(true);
  });
});

describe("formatting", () => {
  it("formats elapsed time", () => {
    expect(formatElapsed(0)).toBe("0:00");
    expect(formatElapsed(65_400)).toBe("1:05");
    expect(formatElapsed(3_725_000)).toBe("1:02:05");
  });

  it("labels each state", () => {
    expect(jobStateLabel({ state: "rejected", line: 1, command: "", message: "" })).toBe(
      "Line rejected",
    );
    expect(jobStateLabel({ state: "failed", reason: "" })).toBe("Failed");
  });
});
