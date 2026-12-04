<script lang="ts">
  import { Frame } from "@lucide/svelte";
  import type { JobAnchor } from "#lib/bindings/gcode/JobAnchor.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { machine } from "#lib/machine/connection.svelte.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import { formatPosition, mm } from "#lib/machine/status.js";
  import { ANCHORS, START_FROM, frameLaserLabel, jobSetup as setup } from "./job-setup.svelte.js";

  /**
   * Where the job goes, shared by the job dialog and the Preview panel so
   * they stay identical: start from, the job origin grid, the head and user
   * origin, and how Frame traces the job. Both edit `jobSetup.placement`.
   */
  let {
    framing,
  }: {
    /**
     * The framing options: "button" adds a Frame button (the dialog),
     * "option" only the Rubber band choice (the Preview panel, whose Frame
     * is on the mode bar), "none" hides them (export).
     */
    framing: "button" | "option" | "none";
  } = $props();

  const profile = $derived(machineSettings.profile);
  const position = $derived(machine.status?.workPosition ?? null);

  const ANCHOR_LABELS: Record<JobAnchor, string> = {
    topLeft: "Top left",
    top: "Top",
    topRight: "Top right",
    left: "Left",
    center: "Center",
    right: "Right",
    bottomLeft: "Bottom left",
    bottom: "Bottom",
    bottomRight: "Bottom right",
  };
</script>

<div class="grid grid-cols-[1fr_auto] gap-4 text-sm">
  <fieldset class="space-y-1.5">
    <legend class="mb-1.5 font-medium">Start from</legend>
    {#each START_FROM as option (option.value)}
      {@const why = setup.unavailable(option.value)}
      <label class="flex items-start gap-2" title={why ?? undefined}>
        <input
          type="radio"
          name="start-from"
          class="mt-0.5 size-3.5 accent-primary"
          checked={setup.placement.startFrom === option.value}
          onchange={() => setup.setStartFrom(option.value)}
        />
        <span class={why ? "text-muted-foreground" : undefined}>{option.label}</span>
      </label>
    {/each}
  </fieldset>

  <fieldset class="space-y-1.5" disabled={!setup.anchored}>
    <legend class="mb-1.5 font-medium">Job origin</legend>
    <div
      class="grid w-fit grid-cols-3 gap-1"
      title={setup.anchored
        ? undefined
        : "Used when starting from the current position or user origin"}
    >
      {#each ANCHORS as anchor (anchor)}
        {@const selected = setup.placement.anchor === anchor}
        <button
          type="button"
          aria-label={ANCHOR_LABELS[anchor]}
          aria-pressed={selected}
          class={[
            "grid size-6 place-items-center rounded-sm border transition-colors disabled:opacity-40",
            selected ? "border-primary bg-primary" : "hover:bg-muted",
          ]}
          onclick={() => setup.setAnchor(anchor)}
        >
          <span
            class={[
              "size-1.5 rounded-full",
              selected ? "bg-primary-foreground" : "bg-muted-foreground",
            ]}
          ></span>
        </button>
      {/each}
    </div>
  </fieldset>
</div>

<div class="space-y-1 text-xs text-muted-foreground">
  <p>
    Head: {machine.connected ? formatPosition(position) : "not connected"}
  </p>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <span>
      User origin: {setup.userOrigin
        ? `X ${mm(setup.userOrigin.x)} Y ${mm(setup.userOrigin.y)}`
        : "not set"}
    </span>
    <Button
      size="sm"
      variant="outline"
      disabled={!setup.canSetOrigin}
      title={setup.canSetOrigin ? undefined : "Connect to a machine to set the user origin."}
      onclick={() => void setup.setUserOrigin()}
    >
      Set user origin here
    </Button>
  </div>
</div>

{#if framing !== "none"}
  <div class="space-y-1.5 rounded-md border p-2 text-sm">
    <div class="flex items-center gap-3">
      {#if framing === "button"}
        <Button
          size="sm"
          variant="outline"
          disabled={!setup.canFrame}
          title="Trace the job's outline on the bed, placed as above"
          onclick={() => void setup.frame()}
        >
          <Frame />Frame
        </Button>
      {/if}
      <label class="flex items-center gap-2">
        <input
          type="checkbox"
          class="size-3.5 accent-primary"
          checked={setup.frameShape === "rubberBand"}
          onchange={(event) =>
            setup.setFrameShape(event.currentTarget.checked ? "rubberBand" : "box")}
        />
        {framing === "button" ? "Rubber band" : "Frame with a rubber band"}
      </label>
    </div>
    <p
      class={[
        "text-xs",
        profile && profile.framePower > 0
          ? "font-medium text-destructive"
          : "text-muted-foreground",
      ]}
    >
      {frameLaserLabel(profile)}. Change it in the machine profile.
    </p>
  </div>
{/if}
