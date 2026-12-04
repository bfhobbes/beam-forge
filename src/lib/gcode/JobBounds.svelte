<script lang="ts">
  import { TriangleAlert } from "@lucide/svelte";
  import type { JobSummary } from "#lib/bindings/gcode/JobSummary.js";
  import { mm } from "#lib/machine/status.js";

  /**
   * A job summary's bounds, size and cut, and its out-of-bed warning; shared
   * by the job dialog and the Preview panel.
   */
  let { summary }: { summary: JobSummary } = $props();
</script>

<dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-sm tabular-nums">
  <dt class="text-muted-foreground">Bounds</dt>
  <dd>
    X {mm(summary.bounds.min.x)} Y {mm(summary.bounds.min.y)} to X {mm(summary.bounds.max.x)}
    Y {mm(summary.bounds.max.y)}
  </dd>
  <dt class="text-muted-foreground">Size</dt>
  <dd>
    {mm(summary.bounds.max.x - summary.bounds.min.x)} × {mm(
      summary.bounds.max.y - summary.bounds.min.y,
    )} mm
  </dd>
  <dt class="text-muted-foreground">Cut</dt>
  <dd>{Math.round(summary.cutLength)} mm, {summary.lines} lines</dd>
</dl>
{#if summary.warning}
  <p
    role="alert"
    class="flex items-start gap-2 rounded-md border border-destructive/50 p-2 text-sm text-destructive"
  >
    <TriangleAlert class="mt-0.5 size-4 shrink-0" />{summary.warning}
  </p>
{/if}
