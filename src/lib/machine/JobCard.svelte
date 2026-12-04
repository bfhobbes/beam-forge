<script lang="ts">
  import { Pause, Play, Square } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { testGrid } from "#lib/test-grid/generator.svelte.js";
  import { textEditing } from "#lib/text/text-editing.svelte.js";
  import { formatElapsed, jobStateLabel, machineJob as job } from "./job.svelte.js";
  import { keepAwake } from "./keep-awake.svelte.js";
  import OverrideSliders from "./OverrideSliders.svelte";
  import { estimateError, formatError } from "./run.svelte.js";

  /**
   * The job card under Machine's bed view, full width: the running or last
   * job's progress, layer and time left, overrides, Pause/Resume and Stop,
   * the rejected-line prompt, the outcome and, after a test grid burn, the
   * prompt to save a cell as a preset.
   */

  const progress = $derived(job.progress);
  const jobState = $derived(progress?.state);
  const percent = $derived(job.fraction === null ? null : Math.round(job.fraction * 100));
  /** The design run this progress belongs to, if it is one. */
  const run = $derived(job.run && job.run.name === progress?.name ? job.run : null);
  const layerName = $derived.by(() => {
    if (!run || run.layer < 0) return null;
    const id = run.timeline.layers[run.layer]!.layerId;
    return editor.doc.layers.find((layer) => layer.id === id)?.name ?? id;
  });
  const outcomeError = $derived(run?.outcome ? estimateError(run.outcome) : null);
  const ESTIMATE_HINT = "Estimated from the machine profile's rates and accelerations";
  // A test grid in the design: once a run has burned it, its cells are ready to judge.
  const hasGrid = $derived(testGrid.cells !== null);
  const gridBurned = $derived(
    hasGrid &&
      run?.outcome?.state.state === "finished" &&
      testGrid.burnedIn(run.timeline.layers.map((layer) => layer.layerId)),
  );
</script>

{#snippet keepAwakeToggle()}
  <label class="ml-auto flex items-center gap-2 text-xs text-muted-foreground">
    <input
      type="checkbox"
      class="size-3.5 accent-primary"
      checked={keepAwake.enabled}
      onchange={(event) => void keepAwake.set(event.currentTarget.checked)}
    />
    Keep this computer awake while a job runs
  </label>
{/snippet}

<section aria-label="Job" class="space-y-2 border-t bg-background px-3 py-2 text-sm">
  {#if progress && jobState}
    <!-- Row 1: name, state, a full-width progress bar, lines and times. -->
    <div class="flex items-center gap-3">
      <span class="max-w-48 shrink-0 truncate font-medium" title={progress.name}>
        {progress.name}
      </span>
      <span
        role="status"
        class={jobState.state === "failed" || jobState.state === "rejected"
          ? "shrink-0 font-medium text-destructive"
          : "shrink-0 text-muted-foreground"}
      >
        {jobStateLabel(jobState)}
      </span>
      <div
        role="progressbar"
        aria-label="Lines acknowledged"
        aria-valuemin={0}
        aria-valuemax={progress.total ?? undefined}
        aria-valuenow={progress.acknowledged}
        class="h-2 min-w-24 flex-1 overflow-hidden rounded-full bg-muted"
      >
        <div
          class="h-full rounded-full bg-primary transition-[width]"
          style:width="{percent ?? 0}%"
        ></div>
      </div>
      <span class="shrink-0 text-xs text-muted-foreground tabular-nums">
        {progress.acknowledged}{progress.total === null ? "" : ` / ${progress.total}`} lines
        {#if percent !== null}· {percent}%{/if}
      </span>
    </div>

    <!-- Row 2: layer, elapsed and time left, or how it ended. -->
    <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      {#if run && job.active}
        <span class="truncate">
          Layer <span class="text-foreground">{layerName ?? "–"}</span>
          {#if run.layer >= 0}({run.layer + 1} of {run.timeline.layers.length}){/if}
        </span>
      {/if}
      <span class="tabular-nums" title="Elapsed">{formatElapsed(progress.elapsedMs)} elapsed</span>
      {#if run && job.active}
        <span class="tabular-nums" title={ESTIMATE_HINT}>
          ~{formatElapsed(run.remaining * 1000)} left
        </span>
      {/if}
      {#if run?.outcome}
        <span role="status" class="tabular-nums" title={ESTIMATE_HINT}>
          {run.outcome.state.state === "finished" ? "Finished in" : "Ran for"}
          <span class="text-foreground">{formatElapsed(run.outcome.actualMs)}</span>
          · estimated {formatElapsed(run.outcome.estimateMs)}
          {#if outcomeError !== null}({formatError(outcomeError)}){/if}
        </span>
      {/if}
      {#if progress.note}
        <span role="status">{progress.note}</span>
      {/if}
      {@render keepAwakeToggle()}
    </div>

    <!-- Row 3: the controls, or what went wrong. -->
    {#if jobState.state === "rejected"}
      <div
        role="alert"
        class="flex flex-wrap items-center gap-3 rounded-lg border border-destructive/40 p-2"
      >
        <div class="min-w-0 flex-1">
          <p>
            The machine rejected line {jobState.line}
            <code class="rounded bg-muted px-1 font-mono text-xs">{jobState.command}</code>
            and is holding.
          </p>
          <p class="text-xs text-muted-foreground">{jobState.message}</p>
        </div>
        <div class="flex gap-2">
          <Button size="sm" onclick={() => job.resume()}><Play />Continue</Button>
          <Button size="sm" variant="destructive" onclick={() => job.stop()}>
            <Square />Abort
          </Button>
        </div>
      </div>
    {:else if job.active}
      <div class="flex flex-wrap items-center gap-3">
        <div class="min-w-64 flex-1"><OverrideSliders /></div>
        <div class="flex gap-2">
          {#if jobState.state === "paused"}
            <Button size="sm" class="w-24" onclick={() => job.resume()}><Play />Resume</Button>
          {:else}
            <Button
              size="sm"
              variant="outline"
              class="w-24"
              disabled={jobState.state !== "running"}
              onclick={() => job.pause()}
            >
              <Pause />Pause
            </Button>
          {/if}
          <Button
            size="sm"
            variant="destructive"
            class="w-24"
            disabled={jobState.state === "stopping"}
            onclick={() => job.stop()}
          >
            <Square />Stop
          </Button>
        </div>
      </div>
    {:else if jobState.state === "stopped" && jobState.warning}
      <p role="alert" class="text-destructive">{jobState.warning}</p>
    {:else if jobState.state === "failed"}
      <p role="alert" class="text-destructive">{jobState.reason}</p>
    {/if}
  {:else}
    <div class="flex flex-wrap items-baseline gap-x-3">
      <span class="font-medium">No job</span>
      <span class="text-xs text-muted-foreground">Run from Preview, or Run file…</span>
      {@render keepAwakeToggle()}
    </div>
  {/if}

  {#if job.error}
    <p role="alert" class="text-destructive">{job.error}</p>
  {/if}

  {#if !job.active && testGrid.available && hasGrid}
    <div
      role="status"
      class={gridBurned
        ? "flex flex-wrap items-center gap-2 rounded-lg border border-primary/40 bg-primary/5 p-2 text-xs"
        : "flex flex-wrap items-center gap-2 rounded-lg border p-2 text-xs text-muted-foreground"}
    >
      <p class="min-w-0 flex-1">
        {gridBurned
          ? "Test grid burned. Pick the cell that came out best to save its settings as a material preset."
          : "This design has a material test grid. Burn it on a scrap of the material, then save the best cell as a preset."}
      </p>
      <Button
        size="sm"
        variant={gridBurned ? "default" : "outline"}
        onclick={() => testGrid.pick()}
      >
        Save a test cell as preset…
      </Button>
      <Button
        size="sm"
        variant="ghost"
        onclick={() => void testGrid.open(textEditing.defaults.fontFamily)}
      >
        New grid…
      </Button>
    </div>
  {/if}
</section>
