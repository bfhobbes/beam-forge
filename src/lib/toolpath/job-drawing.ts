/**
 * What the canvas draws for a toolpath: the design preview's playback, or a
 * running job followed on its own toolpath. Kept apart so the design can be
 * played back in Preview while a job runs.
 */
import { MISSING_LAYER_COLOR } from "#lib/canvas/scene.js";
import type { ToolpathDrawing } from "./render.js";
import type { PlaybackPoint, Timeline } from "./timeline.js";

/** A layer as the drawing needs it: its id and colour. */
export interface LayerColor {
  id: string;
  color: string;
}

/** The colour of each of the timeline's layers, grey for one the design no longer has. */
export function layerColors(timeline: Timeline, layers: readonly LayerColor[]): string[] {
  return timeline.layers.map(
    (layer) =>
      layers.find((candidate) => candidate.id === layer.layerId)?.color ?? MISSING_LAYER_COLOR,
  );
}

/** A job followed on its toolpath: a `DesignRun`, as far as the canvas cares. */
export interface FollowedJob {
  readonly timeline: Timeline;
  /** Moves done and where the machine reports the head. */
  readonly point: PlaybackPoint;
}

/**
 * The running (or last) design run as the canvas draws it: moves done solid,
 * the rest faint, the head at the reported position.
 */
export function jobDrawing(run: FollowedJob, layers: readonly LayerColor[]): ToolpathDrawing {
  return { timeline: run.timeline, colors: layerColors(run.timeline, layers), progress: run.point };
}
