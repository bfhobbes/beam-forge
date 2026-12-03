<script lang="ts">
  import { Timer } from "@lucide/svelte";
  import { PREVIEW_NO_TOOLPATH } from "#lib/toolpath/adapter.js";
  import JobTimeLayers from "#lib/toolpath/JobTimeLayers.svelte";
  import { jobTime } from "#lib/toolpath/estimate.svelte.js";
  import { clock } from "#lib/toolpath/timeline.js";

  /**
   * Preview's right column: the estimated job time, layer by layer. The
   * mode bar's estimate keeps it up to date.
   */
  const estimate = $derived(jobTime.estimate);
</script>

<aside
  aria-label="Preview"
  class="flex h-full flex-col gap-3 overflow-auto bg-background p-3 text-sm"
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
</aside>
