import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { JobState } from "#lib/bindings/JobState.js";
import type { MachineProfile } from "#lib/bindings/MachineProfile.js";
import type { MachineStatus } from "#lib/bindings/MachineStatus.js";
import type { OverrideKind } from "#lib/bindings/OverrideKind.js";
import type { Preflight } from "#lib/bindings/Preflight.js";
import type { FrameShape } from "#lib/bindings/gcode/FrameShape.js";
import { lifecycle as appLifecycle, type Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { jobAdapter, type DocumentJob, type FrameRequest, type JobAdapter } from "./job-adapter.js";
import { clampOverride } from "./overrides.js";
import { machineConsole } from "./console.svelte.js";
import {
  acknowledgements,
  blocked,
  checklist,
  checklistNeeded,
  preflightPrefs,
  withFraming,
  type ChecklistItem,
} from "./preflight.svelte.js";
import { machineSettings } from "./settings.svelte.js";
import { DesignRun, outcomeNote } from "./run.svelte.js";

/** Why close and updates are refused while a job runs. */
export const BUSY_REASON = "Running job";

/** What running a file depends on besides the machine. */
export interface FileRunOptions {
  /** The active machine profile, or null for GRBL defaults. */
  profile: () => MachineProfile | null;
  /**
   * Whether the checklist shows even when everything passes, and whether it
   * asks if the file was framed.
   */
  prefs: { readonly alwaysShow: boolean; readonly askFramed: boolean };
}

/** A picked file waiting on its pre-run checklist. */
export interface FileChecklist {
  name: string;
  items: ChecklistItem[];
  /** Why the file can't be framed (e.g. it uses G92), or null if it can. */
  frameRefusal: string | null;
  /** Framed since it was picked. */
  framed: boolean;
}

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export function isDone(state: JobState): boolean {
  return state.state === "finished" || state.state === "stopped" || state.state === "failed";
}

/** The job's state in a few words, e.g. `Paused` or `Stopped`. */
export function jobStateLabel(state: JobState): string {
  switch (state.state) {
    case "running":
      return "Running";
    case "paused":
      return "Paused";
    case "rejected":
      return "Line rejected";
    case "stopping":
      return "Stopping…";
    case "finished":
      return "Finished";
    case "stopped":
      return "Stopped";
    case "failed":
      return "Failed";
  }
}

/** `m:ss`, or `h:mm:ss` past an hour. */
export function formatElapsed(ms: number): string {
  const total = Math.floor(ms / 1000);
  const seconds = String(total % 60).padStart(2, "0");
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3600);
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${minutes}:${seconds}`;
}

/**
 * The GCode job as the UI sees it: its latest progress and the commands that
 * run, pause, resume, stop and override it. A running job holds the
 * lifecycle busy, so the window can't close and updates won't install
 * under it. A design run from the editor is also followed on its toolpath
 * (`run`).
 */
export class MachineJob {
  progress = $state.raw<JobProgress | null>(null);
  /** The design being run (or last run), followed on its toolpath; null for a file or a frame. */
  run = $state.raw<DesignRun | null>(null);
  /**
   * Override percentages asked for, by kind, until a job starts or ends.
   * The status reports' `overrides` say where the machine got to.
   */
  overrideTargets = $state.raw<Partial<Record<OverrideKind, number>>>({});
  /** The last failed command, until the next one. */
  error = $state("");
  /**
   * The picked file's pre-run checklist while it waits for the user to
   * start or cancel it; null otherwise.
   */
  fileChecklist = $state.raw<FileChecklist | null>(null);
  /** True while a picked file is being started. */
  starting = $state(false);
  /** True while the picked file's frame is being started. */
  framing = $state(false);

  readonly #adapter: JobAdapter;
  readonly #lifecycle: Lifecycle;
  #release: (() => void) | null = null;
  /** Progress events seen, to tell whether one arrived while a job started. */
  #updates = 0;

  readonly #log: (note: string) => void;
  readonly #files: FileRunOptions;
  readonly #started = new Set<() => void>();

  /**
   * `log` records each finished design run's time against its estimate;
   * `files` gives running a file its profile and checklist preferences.
   */
  constructor(
    adapter: JobAdapter,
    lifecycle: Lifecycle,
    log: (note: string) => void = () => {},
    files: FileRunOptions = {
      profile: () => null,
      prefs: { alwaysShow: false, askFramed: false },
    },
  ) {
    this.#adapter = adapter;
    this.#lifecycle = lifecycle;
    this.#log = log;
    this.#files = files;
  }

  /** True from the start of a job until its last progress. */
  get active(): boolean {
    return this.progress !== null && !isDone(this.progress.state);
  }

  get paused(): boolean {
    const state = this.progress?.state.state;
    return state === "paused" || state === "rejected";
  }

  /** Acknowledged lines as a fraction of the total, or null if unknown. */
  get fraction(): number | null {
    const total = this.progress?.total;
    if (!this.progress || !total) return null;
    return Math.min(1, this.progress.acknowledged / total);
  }

  /**
   * Calls `listener` each time a design run or a file run starts: not a
   * frame, a refused or failed start, or a cancelled checklist. Returns the
   * cleanup.
   */
  onStarted(listener: () => void): () => void {
    this.#started.add(listener);
    return () => this.#started.delete(listener);
  }

  /** Follows job progress. Returns the cleanup. */
  async start(): Promise<() => void> {
    const stop = await this.#adapter.onProgress((progress) => this.#update(progress));
    const current = await this.#adapter.current();
    // An event may have arrived meanwhile; it is newer.
    if (current && !this.progress) this.#update(current);
    return () => {
      stop();
      this.#setBusy(false);
    };
  }

  /**
   * Asks for a GCode file and runs its pre-run checks. Starts it straight
   * away if they all pass (unless the checklist is always shown); otherwise
   * holds them in `fileChecklist` for `startFile` or `cancelFile`.
   */
  async runFile(): Promise<void> {
    this.error = "";
    this.fileChecklist = null;
    let picked;
    try {
      picked = await this.#adapter.pickFile(this.#files.profile());
    } catch (cause) {
      this.error = message(cause);
      return;
    }
    if (!picked) return;
    const items = checklist(picked.preflight, this.#files.prefs.askFramed ? false : null);
    if (checklistNeeded(items, this.#files.prefs.alwaysShow)) {
      this.fileChecklist = {
        name: picked.name,
        items,
        frameRefusal: picked.frameRefusal,
        framed: false,
      };
      return;
    }
    await this.#startFile(items);
  }

  /**
   * Starts the file in `fileChecklist`, acknowledging its warnings. Does
   * nothing while a check blocks. Returns whether it started; `error` says
   * why not. Refused or not, the checklist closes: the file is checked
   * again when it is next picked.
   */
  async startFile(): Promise<boolean> {
    const pending = this.fileChecklist;
    if (!pending || blocked(pending.items) || this.starting) return false;
    this.starting = true;
    try {
      return await this.#startFile(pending.items);
    } finally {
      this.starting = false;
      this.fileChecklist = null;
    }
  }

  /** Closes the file's checklist without starting it. */
  cancelFile(): void {
    if (!this.starting && !this.framing) this.fileChecklist = null;
  }

  /** The file in `fileChecklist` can be framed now: it has known bounds and nothing else runs. */
  get canFrameFile(): boolean {
    const pending = this.fileChecklist;
    return (
      pending !== null &&
      pending.frameRefusal === null &&
      !this.active &&
      !this.starting &&
      !this.framing
    );
  }

  /**
   * Traces the file in `fileChecklist` as `shape`, around the head if the
   * file starts wherever the head is, and marks it framed. Returns whether
   * the frame started; `error` says why not.
   */
  async frameFile(shape: FrameShape): Promise<boolean> {
    const pending = this.fileChecklist;
    if (!pending || !this.canFrameFile) return false;
    this.framing = true;
    try {
      const framed = await this.#run(
        () => this.#adapter.frameFile(this.#files.profile(), shape),
        true,
      );
      if (framed && this.fileChecklist === pending) {
        this.fileChecklist = { ...pending, items: withFraming(pending.items, true), framed: true };
      }
      return framed;
    } finally {
      this.framing = false;
    }
  }

  async #startFile(items: readonly ChecklistItem[]): Promise<boolean> {
    const started = await this.#run(
      () => this.#adapter.runFile(this.#files.profile(), acknowledgements(items)),
      true,
    );
    if (started) this.#notifyStarted();
    return started;
  }

  #notifyStarted(): void {
    for (const listener of this.#started) listener();
  }

  /**
   * Generates GCode from the design in memory and streams it, through the
   * same job path as a file, then follows it on its toolpath. Returns
   * whether it started; `error` says why not.
   */
  async runDocument(job: DocumentJob): Promise<boolean> {
    const started = await this.#run(async () => {
      const seen = this.#updates;
      const plan = await this.#adapter.runDocument(job);
      const run = new DesignRun(plan);
      // The job's first progress may have arrived before its plan.
      if (this.#updates !== seen && this.progress) this.#follow(run, this.progress);
      this.run = run;
    }, true);
    if (started) this.#notifyStarted();
    return started;
  }

  /** The pre-run checklist for `job`, or null if it couldn't be made; `error` says why. */
  async preflight(job: DocumentJob): Promise<Preflight | null> {
    this.error = "";
    try {
      return await this.#adapter.preflight(job);
    } catch (cause) {
      this.error = message(cause);
      return null;
    }
  }

  /**
   * The pre-run checklist for `job`, leaving `error` alone (it belongs to the
   * last command): for checks shown live, not before a start. Throws why
   * they couldn't be run.
   */
  checks(job: DocumentJob): Promise<Preflight> {
    return this.#adapter.preflight(job);
  }

  /**
   * For closing the app mid-job: stops the job and resolves once the machine
   * has turned the laser off and is idle. False if it couldn't confirm that;
   * `error` says why.
   */
  async stopForClose(): Promise<boolean> {
    return this.#run(() => this.#adapter.stopAndWait());
  }

  /** Frames the job on the bed. Returns whether it started; `error` says why not. */
  async frame(request: FrameRequest): Promise<boolean> {
    return this.#run(() => this.#adapter.frame(request), true);
  }

  /** Follows the head's reported position on a running design. */
  follow(status: MachineStatus | null): void {
    this.run?.onStatus(status);
  }

  /** Moves the feed or laser power override towards `percent`, live. */
  async setOverride(kind: OverrideKind, percent: number): Promise<void> {
    const target = clampOverride(percent);
    this.overrideTargets = { ...this.overrideTargets, [kind]: target };
    await this.#run(() => this.#adapter.setOverride(kind, target));
  }

  async pause(): Promise<void> {
    await this.#run(() => this.#adapter.pause());
  }

  async resume(): Promise<void> {
    await this.#run(() => this.#adapter.resume());
  }

  async stop(): Promise<void> {
    await this.#run(() => this.#adapter.stop());
  }

  async #run(command: () => Promise<unknown>, starts = false): Promise<boolean> {
    this.error = "";
    // A new job replaces the last design run, even if it fails to start.
    if (starts) {
      this.run = null;
      this.overrideTargets = {};
    }
    try {
      await command();
      return true;
    } catch (cause) {
      this.error = message(cause);
      return false;
    }
  }

  #update(progress: JobProgress): void {
    this.#updates++;
    this.progress = progress;
    if (this.run) this.#follow(this.run, progress);
    if (isDone(progress.state)) this.overrideTargets = {};
    this.#setBusy(!isDone(progress.state));
  }

  /** Feeds a design run its progress, logging how its time compared with the estimate once it finishes. */
  #follow(run: DesignRun, progress: JobProgress): void {
    const ended = run.done;
    run.onProgress(progress);
    if (ended || !run.outcome) return;
    const note = outcomeNote(run.name, run.outcome);
    if (note) this.#log(note);
  }

  #setBusy(busy: boolean): void {
    if (busy && !this.#release) {
      this.#release = this.#lifecycle.beginBusy(BUSY_REASON);
    } else if (!busy && this.#release) {
      this.#release();
      this.#release = null;
    }
  }
}

export const machineJob = new MachineJob(
  jobAdapter,
  appLifecycle,
  (note) => machineConsole.note(note),
  { profile: () => machineSettings.profile, prefs: preflightPrefs },
);
