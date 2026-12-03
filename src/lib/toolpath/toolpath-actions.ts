import type { Action } from "#lib/actions/registry.svelte.js";
import type { ToolpathPreview } from "./preview.svelte.js";

/**
 * Toolpath playback from the palette and Space. Playable only where the
 * workspace says (Preview, not following a job) and once there is a plan.
 */
export function toolpathActions(
  preview: ToolpathPreview,
  workspace: { readonly playsToolpath: boolean },
): Action[] {
  return [
    {
      id: "view.toolpath-play",
      title: "Play or pause toolpath preview",
      group: "View",
      keywords: ["preview", "simulate", "playback", "toolpath"],
      enabled: () => workspace.playsToolpath && preview.timeline !== null,
      hint: "Go to Preview to play the toolpath",
      run: () => preview.playPause(),
    },
  ];
}
