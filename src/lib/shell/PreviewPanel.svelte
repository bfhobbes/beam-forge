<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { FileDown, Frame, ListChecks, Move, Ruler, Timer } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import JobBounds from "#lib/gcode/JobBounds.svelte";
  import JobPlacementControls from "#lib/gcode/JobPlacementControls.svelte";
  import { frameLaserLabel, jobSetup as setup } from "#lib/gcode/job-setup.svelte.js";
  import { PREVIEW_UNAVAILABLE } from "#lib/machine/adapter.js";
  import { machine } from "#lib/machine/connection.svelte.js";
  import { machineJob } from "#lib/machine/job.svelte.js";
  import PreflightChecklist from "#lib/machine/PreflightChecklist.svelte";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import { PREVIEW_NO_TOOLPATH } from "#lib/toolpath/adapter.js";
  import JobTimeLayers from "#lib/toolpath/JobTimeLayers.svelte";
  import { jobTime } from "#lib/toolpath/estimate.svelte.js";
  import { clock } from "#lib/toolpath/timeline.js";

  /**
   * Preview's right column, the job as it would run: the estimate by layer
   * (the mode bar's estimate keeps it up to date), its bounds, its
   * placement, the live pre-run checks and Export GCode. Run and Frame are
   * on the mode bar. Design: docs/research/workspace-modes.md, "Preview".
   */

  /** How long the checks wait for changes to settle before running again. */
  const CHECKS_DELAY_MS = 300;

  const estimate = $derived(jobTime.estimate);
  const summary = $derived(setup.summary);
  const checks = $derived(setup.liveChecklist);
  const profile = $derived(machineSettings.profile);

  // The summary follows placement changes while the panel shows.
  onMount(() => setup.watch());

  // ...and the rest of what places the job.
  const position = $derived(machine.status?.workPosition ?? null);
  const positionKey = $derived(position ? `${position.x},${position.y}` : "");
  $effect(() => {
    void [editor.doc, machineSettings.profile, machine.connected, positionKey];
    untrack(() => void setup.refreshSummary());
  });

  // The checks re-run (debounced) when the document, profile, placement,
  // connection or machine state changes, and when a frame or job ends.
  const machineState = $derived(machine.status?.state.name ?? "");
  $effect(() => {
    void [
      editor.doc,
      machineSettings.profile,
      setup.placement,
      machine.connected,
      positionKey,
      machineState,
      machineJob.active,
    ];
    const timer = setTimeout(() => void setup.refreshChecks(), CHECKS_DELAY_MS);
    return () => clearTimeout(timer);
  });
</script>

<aside
  aria-label="Preview"
  class="flex h-full flex-col gap-4 overflow-auto bg-background p-3 text-sm"
>
  <section aria-label="Estimate" class="space-y-2">
    <h2 class="flex items-center gap-1.5 font-medium">
      <Timer class="size-4" />Estimated job time
      {#if estimate}
        <span class="ml-auto tabular-nums">~{clock(estimate.seconds)}</span>
      {/if}
    </h2>
    {#if estimate}
      <JobTimeLayers {estimate} />
      <p class="text-xs text-muted-foreground">
        From the machine profile's rates and accelerations
      </p>
    {:else}
      <p class="text-xs text-muted-foreground" role="status">
        {jobTime.problem || (jobTime.available ? "Estimating…" : PREVIEW_NO_TOOLPATH)}
      </p>
    {/if}
  </section>

  <!-- The browser preview can't plan the job: the estimate's message covers both. -->
  {#if setup.available}
    <section aria-label="Bounds" class="space-y-2">
      <h2 class="flex items-center gap-1.5 font-medium"><Ruler class="size-4" />Bounds</h2>
      {#if setup.problem}
        <p role="status" class="text-xs text-muted-foreground">{setup.problem}</p>
      {:else if summary}
        <JobBounds {summary} />
      {:else}
        <p role="status" class="text-xs text-muted-foreground">Placing the job…</p>
      {/if}
    </section>
  {/if}

  <section aria-label="Placement" class="space-y-3">
    <h2 class="flex items-center gap-1.5 font-medium"><Move class="size-4" />Placement</h2>
    <JobPlacementControls framing="option" />
  </section>

  <section aria-label="Before you run" class="space-y-2">
    <h2 class="flex items-center gap-1.5 font-medium">
      <ListChecks class="size-4" />Before you run
    </h2>
    {#if !setup.available}
      <p class="text-xs text-muted-foreground">{PREVIEW_UNAVAILABLE}</p>
    {:else if !machine.connected}
      <p class="text-xs text-muted-foreground">Connect to a machine to run the checks.</p>
    {:else if setup.checksProblem}
      <p role="status" class="text-xs text-muted-foreground">{setup.checksProblem}</p>
    {:else if checks}
      <PreflightChecklist items={checks} askFramed>
        {#snippet action(item)}
          {#if item.id === "framed" && item.level !== "pass"}
            <Button
              size="sm"
              variant="outline"
              disabled={!setup.canFrame}
              title={frameLaserLabel(profile)}
              onclick={() => void setup.frame()}
            >
              <Frame />Frame now
            </Button>
          {/if}
        {/snippet}
      </PreflightChecklist>
    {:else}
      <p role="status" class="text-xs text-muted-foreground">Checking…</p>
    {/if}
    {#if setup.error && !setup.mode}
      <p role="alert" class="text-xs text-destructive">{setup.error}</p>
    {/if}
  </section>

  <div class="mt-auto pt-1">
    <Button
      variant="outline"
      size="sm"
      class="w-full"
      disabled={!setup.available}
      title={setup.available ? undefined : "GCode export needs the desktop app"}
      onclick={() => setup.open("export")}
    >
      <FileDown />Export GCode…
    </Button>
  </div>
</aside>
