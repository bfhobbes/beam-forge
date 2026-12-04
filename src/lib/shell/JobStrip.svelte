<script lang="ts">
  import { Pause, Play, Square } from "@lucide/svelte";
  import { actions as registry } from "#lib/actions/registry.svelte.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Tooltip from "#lib/components/ui/tooltip/index.js";
  import { formatElapsed, jobStateLabel, machineJob } from "#lib/machine/job.svelte.js";
  import type { JobStrip } from "./job-strip.svelte.js";

  /**
   * The running job on the mode bar, outside Machine: its name, progress and
   * time left, Pause/Resume and Stop. Clicking the name or bar opens Machine.
   */

  let { strip }: { strip: JobStrip } = $props();

  const paused = $derived(machineJob.paused);
  const toggle = $derived(
    paused
      ? { id: "machine.job.resume", label: "Resume", icon: Play }
      : { id: "machine.job.pause", label: "Pause", icon: Pause },
  );
  const controls = $derived([toggle, { id: "machine.job.stop", label: "Stop", icon: Square }]);
  const state = $derived(machineJob.progress ? jobStateLabel(machineJob.progress.state) : "");
</script>

{#if strip.visible}
  <div
    data-testid="job-strip"
    class="flex min-w-0 items-center gap-1 rounded-md border px-1 py-0.5"
  >
    <button
      type="button"
      class="flex min-w-0 items-center gap-2 rounded-sm px-1.5 py-0.5 text-xs hover:bg-muted"
      title="{strip.name}: {state}. Go to Machine"
      aria-label="{strip.name}, {state}{strip.percent === null
        ? ''
        : `, ${strip.percent}%`}. Go to Machine"
      onclick={() => strip.open()}
    >
      <span class={["truncate font-medium", strip.narrow ? "max-w-20" : "max-w-40"]}>
        {strip.name}
      </span>
      <span
        role="progressbar"
        aria-label="Job progress"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={strip.percent ?? undefined}
        class="h-1.5 w-20 shrink-0 overflow-hidden rounded-full bg-muted"
      >
        <span
          class="block h-full rounded-full bg-primary transition-[width]"
          style:width="{strip.percent ?? 0}%"
        ></span>
      </span>
      {#if strip.percent !== null}
        <span class="shrink-0 text-muted-foreground tabular-nums">{strip.percent}%</span>
      {/if}
      {#if strip.remaining !== null}
        <span class="shrink-0 text-muted-foreground tabular-nums">
          ~{formatElapsed(strip.remaining * 1000)} left
        </span>
      {/if}
    </button>
    {#each controls as control (control.id)}
      {@const action = registry.get(control.id)}
      {@const enabled = action ? registry.enabled(action) : false}
      <Tooltip.Root>
        <Tooltip.Trigger>
          {#snippet child({ props })}
            <span {...props}>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={control.label}
                disabled={!enabled}
                onclick={() => registry.run(control.id)}
              >
                <control.icon />
              </Button>
            </span>
          {/snippet}
        </Tooltip.Trigger>
        <Tooltip.Content>
          {enabled ? action?.title : action && registry.hint(action)}
        </Tooltip.Content>
      </Tooltip.Root>
    {/each}
  </div>
{/if}
