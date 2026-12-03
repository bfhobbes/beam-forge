import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { MachineProfile } from "#lib/bindings/MachineProfile.js";
import type { OverrideKind } from "#lib/bindings/OverrideKind.js";
import type { PickedFile } from "#lib/bindings/PickedFile.js";
import type { Preflight } from "#lib/bindings/Preflight.js";
import type { PreflightCheckId } from "#lib/bindings/PreflightCheckId.js";
import type { FrameShape } from "#lib/bindings/gcode/FrameShape.js";
import type { JobPlacement } from "#lib/bindings/gcode/JobPlacement.js";
import type { RunPlan } from "#lib/bindings/gcode/RunPlan.js";
import type { DesignDocument } from "#lib/bindings/project/DesignDocument.js";
import { desktop } from "#lib/desktop/platform.js";
import { PREVIEW_UNAVAILABLE } from "./adapter.js";

/** What `runDocument` generates GCode from. */
export interface DocumentJob {
  document: DesignDocument;
  /** The active machine profile; GRBL defaults when there is none yet. */
  profile: MachineProfile | null;
  placement: JobPlacement;
  /** Shown in the Job panel, e.g. the project name. */
  name: string;
  /**
   * Pre-run warnings the user has seen and accepted. The run refuses if any
   * other check warns, or any blocks, by the time it would start.
   */
  acknowledged?: PreflightCheckId[];
}

/** What `frame` traces: the job `runDocument` would run, placed the same way. */
export interface FrameRequest {
  document: DesignDocument;
  profile: MachineProfile | null;
  placement: JobPlacement;
  /** The bounding box, or the rubber band (convex hull). */
  shape: FrameShape;
}

/** Typed access to the job commands and events in `src-tauri/src/machine/job.rs`. */
export interface JobAdapter {
  /**
   * Asks for a GCode file and checks it against `profile` (the active
   * machine profile; GRBL defaults when null). Its name and pre-run
   * checklist, or null if cancelled. The file is held for `runFile`.
   */
  pickFile(profile: MachineProfile | null): Promise<PickedFile | null>;
  /**
   * Streams the file `pickFile` checked. Refuses if any check blocks, or
   * warns and isn't in `acknowledged`, by the time it would start, or if the
   * file changed since it was checked. The job's name.
   */
  runFile(profile: MachineProfile | null, acknowledged: PreflightCheckId[]): Promise<string>;
  /** The pre-run checklist for the job `runDocument` would run. */
  preflight(job: DocumentJob): Promise<Preflight>;
  /**
   * Generates GCode from the design in memory and streams it. The plan to
   * follow it on the canvas with.
   */
  runDocument(job: DocumentJob): Promise<RunPlan>;
  /**
   * Traces the job's outline with the laser off (or at the profile's
   * low frame power), as a job named "Frame". The job's name.
   */
  frame(request: FrameRequest): Promise<string>;
  /**
   * Traces the file `pickFile` checked, as `shape`, like `frame`: around
   * the head if the file starts wherever the head is. Refuses a file whose
   * bounds are unknown, or that changed since it was checked. The job's name.
   */
  frameFile(profile: MachineProfile | null, shape: FrameShape): Promise<string>;
  /** The running job's progress, or the last job's final progress. */
  current(): Promise<JobProgress | null>;
  pause(): Promise<void>;
  /** Resumes a paused job, or continues past a rejected line. */
  resume(): Promise<void>;
  /** Feed hold, soft reset, then `M5`: the laser off and the machine idle. */
  stop(): Promise<void>;
  /** Stops any running job and resolves once the laser is off and the machine idle. */
  stopAndWait(): Promise<void>;
  /** Moves the feed or laser power override towards `percent` (10-200); status reports show where it got to. */
  setOverride(kind: OverrideKind, percent: number): Promise<void>;
  onProgress(handler: (progress: JobProgress) => void): Promise<() => void>;
}

export const desktopJob: JobAdapter = {
  pickFile: (profile) => invoke<PickedFile | null>("machine_pick_file", { profile }),
  runFile: (profile, acknowledged) => invoke<string>("machine_run_file", { profile, acknowledged }),
  preflight: ({ document, profile, placement, name }) =>
    invoke<Preflight>("machine_preflight", { document, profile, placement, name }),
  runDocument: (job) => invoke<RunPlan>("machine_run_document", { ...job }),
  frame: (request) => invoke<string>("machine_frame", { ...request }),
  frameFile: (profile, shape) => invoke<string>("machine_frame_file", { profile, shape }),
  current: () => invoke<JobProgress | null>("machine_job"),
  pause: () => invoke<void>("machine_job_pause"),
  resume: () => invoke<void>("machine_job_resume"),
  stop: () => invoke<void>("machine_job_stop"),
  stopAndWait: () => invoke<void>("machine_job_stop_wait"),
  setOverride: (kind, percent) => invoke<void>("machine_override", { kind, percent }),
  onProgress: (handler) => listen<JobProgress>("machine:job", (event) => handler(event.payload)),
};

// The browser preview has no machine to stream to.
export const previewJob: JobAdapter = {
  pickFile: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  runFile: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  preflight: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  runDocument: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  frame: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  frameFile: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  current: async () => null,
  pause: async () => {},
  resume: async () => {},
  stop: async () => {},
  stopAndWait: async () => {},
  setOverride: async () => {
    throw new Error(PREVIEW_UNAVAILABLE);
  },
  onProgress: async () => () => {},
};

export const jobAdapter = desktop ? desktopJob : previewJob;
