import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { WorkspaceMode } from "./workspace.svelte.js";

/** Below this window width the strip drops the time left and truncates the name harder. */
export const NARROW_WINDOW = 1280;

/** What the strip reads from the machine's job (`MachineJob`). */
export interface StripJob {
  readonly active: boolean;
  readonly progress: JobProgress | null;
  /** Acknowledged lines as a fraction of the total, or null if unknown. */
  readonly fraction: number | null;
  /** The design run being followed, if any; its name matches `progress.name` while it runs. */
  readonly run: { readonly name: string; readonly remaining: number } | null;
}

export interface JobStripDeps {
  workspace: { readonly mode: WorkspaceMode; show(mode: WorkspaceMode): void };
  job: StripJob;
  /** The window's width in CSS pixels. */
  width: () => number;
}

/**
 * The compact job strip on the mode bar and the dot on the Machine tab: what
 * they show and when, so it is testable without a window. Both show while a
 * job (a frame included) is active and the mode isn't Machine, which shows
 * the job in full.
 */
export class JobStrip {
  readonly #deps: JobStripDeps;

  constructor(deps: JobStripDeps) {
    this.#deps = deps;
  }

  /** The strip shows: a job is active outside Machine. */
  get visible(): boolean {
    return this.#deps.job.active && this.#deps.workspace.mode !== "machine";
  }

  /** The Machine tab shows its "job running" dot: the same rule as the strip. */
  get dot(): boolean {
    return this.visible;
  }

  /** The job's name: the project's for a design run, the file's, or "Frame". */
  get name(): string {
    return this.#deps.job.progress?.name ?? "";
  }

  /** Progress in whole percent, or null if the total is unknown. */
  get percent(): number | null {
    const fraction = this.#deps.job.fraction;
    return fraction === null ? null : Math.round(fraction * 100);
  }

  /** The window is too narrow for the time left. */
  get narrow(): boolean {
    return this.#deps.width() < NARROW_WINDOW;
  }

  /**
   * Seconds left, for a design run in a wide enough window; null for a file,
   * a frame, or a narrow window.
   */
  get remaining(): number | null {
    const { run, progress } = this.#deps.job;
    if (!run || run.name !== progress?.name || this.narrow) return null;
    return run.remaining;
  }

  /** Clicking the strip's name or bar goes to Machine. */
  open(): void {
    this.#deps.workspace.show("machine");
  }
}
