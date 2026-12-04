import type { JobProgress } from "#lib/bindings/JobProgress.js";

/** The name the desktop app runs a frame under (`FRAME_JOB` in `src-tauri/src/machine/job.rs`). */
export const FRAME_JOB = "Frame";

/**
 * What Machine's canvas says over the read-only design while a job with no
 * toolpath view runs (a GCode file or a frame), so the design isn't taken
 * for what is burning. Null when the canvas follows a design run, or when
 * nothing runs.
 */
export function jobViewLabel(progress: JobProgress | null, followed: boolean): string | null {
  if (followed || !progress) return null;
  const { state } = progress.state;
  if (state === "finished" || state === "stopped" || state === "failed") return null;
  if (progress.name === FRAME_JOB) return "Framing";
  return `Running ${progress.name}: no toolpath view for GCode files`;
}
