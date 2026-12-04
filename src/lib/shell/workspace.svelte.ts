import type { Action } from "#lib/actions/registry.svelte.js";

/**
 * The window's workspace mode: design the job (Prepare), check its toolpath
 * (Preview), or run the machine (Machine). Design: docs/research/workspace-modes.md.
 */
export type WorkspaceMode = "prepare" | "preview" | "machine";

export const WORKSPACE_MODES: readonly { id: WorkspaceMode; label: string; title: string }[] = [
  { id: "prepare", label: "Prepare", title: "Go to Prepare" },
  { id: "preview", label: "Preview", title: "Go to Preview" },
  { id: "machine", label: "Machine", title: "Go to Machine" },
];

/** Registry id for switching to a mode; its shortcut comes from the default keymap. */
export const modeActionId = (mode: WorkspaceMode) => `mode.${mode}`;

/** Shown on design-editing actions outside Prepare. */
export const EDIT_IN_PREPARE = "Go to Prepare to edit the design";

/** Actions that change the document but stay available in every mode. */
const EVERY_MODE = new Set(["edit.undo", "edit.redo"]);

const keywords: Record<WorkspaceMode, string[]> = {
  prepare: ["design", "edit", "draw", "mode", "workspace"],
  preview: ["preview", "toolpath", "simulate", "playback", "mode", "workspace"],
  machine: ["machine", "connect", "jog", "job", "laser", "mode", "workspace"],
};

/**
 * The mode store. Per window, starts in Prepare, not persisted. What each
 * mode shows and allows is decided here so it is testable without a window.
 */
export class Workspace {
  mode = $state<WorkspaceMode>("prepare");

  show(mode: WorkspaceMode): void {
    this.mode = mode;
  }

  /**
   * Switches to Machine whenever a design run or a file run starts (see
   * `MachineJob.onStarted`), from any mode. Nothing switches back when the
   * job ends. Returns the cleanup.
   */
  followJobStarts(job: { onStarted(listener: () => void): () => void }): () => void {
    return job.onStarted(() => this.show("machine"));
  }

  /**
   * The design takes selection, drawing and edits, and the tool rail and
   * Fills / Snap toggles show: Prepare only.
   */
  get editing(): boolean {
    return this.mode === "prepare";
  }

  /**
   * The canvas draws the design's planned toolpath, with the playback bar:
   * Preview only. Machine draws the job (`machineJob.run`) instead.
   */
  get showsToolpath(): boolean {
    return this.mode === "preview";
  }

  /** The canvas shows the machine's job, with the job card under it: Machine only. */
  get showsJob(): boolean {
    return this.mode === "machine";
  }

  /** The design's toolpath is (re-)planned: only Preview shows the plan. */
  get plansToolpath(): boolean {
    return this.mode === "preview";
  }

  /** The planned toolpath can be played back: Preview, even while a job runs. */
  get playsToolpath(): boolean {
    return this.mode === "preview";
  }

  /** "Go to Prepare" / "Go to Preview" / "Go to Machine". */
  actions(): Action[] {
    return WORKSPACE_MODES.map((mode) => ({
      id: modeActionId(mode.id),
      title: mode.title,
      group: "View",
      keywords: keywords[mode.id],
      run: () => this.show(mode.id),
    }));
  }

  /**
   * Disables actions that edit the design or pick a tool outside Prepare,
   * with a hint saying where to go. Undo and redo stay available.
   */
  prepareOnly(actions: Action[]): Action[] {
    return actions.map((action) => {
      if (EVERY_MODE.has(action.id)) return action;
      const { enabled, hint } = action;
      return {
        ...action,
        enabled: () => this.editing && (enabled?.() ?? true),
        hint: () =>
          !this.editing ? EDIT_IN_PREPARE : typeof hint === "function" ? hint() : (hint ?? ""),
      };
    });
  }
}

/** This window's workspace. */
export const workspace = new Workspace();
