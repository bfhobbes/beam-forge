<script lang="ts">
  // PROTOTYPE (#67): Machine mode's job card, under the bed view: progress,
  // time left, overrides, pause/stop. Driven by the simulated job.
  import { Pause, Play, Square } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { clock, fakeJob, workspace } from "./modes.svelte.js";

  const label = $derived(
    {
      idle: "No job",
      running: "Running",
      paused: "Paused",
      finished: "Finished",
      stopped: "Stopped",
    }[fakeJob.state],
  );
</script>

<section aria-label="Job" class="flex items-center gap-4 border-t bg-background px-4 py-3 text-sm">
  {#if fakeJob.state === "idle"}
    <p class="text-muted-foreground">
      No job. Run one from <button class="underline" onclick={() => workspace.go("preview")}
        >Preview</button
      >, or use Run file… on the right.
    </p>
  {:else}
    <div class="min-w-0 flex-1 space-y-1.5">
      <div class="flex items-baseline justify-between gap-2">
        <span class="truncate font-medium">{fakeJob.name}</span>
        <span class="text-muted-foreground">{label}</span>
      </div>
      <div class="h-2 overflow-hidden rounded-full bg-muted">
        <div class="h-full bg-primary" style:width="{fakeJob.fraction * 100}%"></div>
      </div>
      <div class="flex justify-between text-xs text-muted-foreground tabular-nums">
        <span
          >{Math.round(fakeJob.fraction * 100)}% · move {fakeJob.completed} of {fakeJob.total}</span
        >
        <span>{clock(fakeJob.elapsed)} elapsed · ~{clock(fakeJob.remaining)} left</span>
      </div>
    </div>
    <div class="flex w-56 flex-col gap-1 text-xs">
      <label class="flex items-center gap-2"
        >Feed <input type="range" class="flex-1 accent-primary" value="100" /> 100%</label
      >
      <label class="flex items-center gap-2"
        >Power <input type="range" class="flex-1 accent-primary" value="100" /> 100%</label
      >
    </div>
    <div class="flex gap-1.5">
      {#if fakeJob.state === "paused"}
        <Button onclick={() => fakeJob.resume()}><Play />Resume</Button>
      {:else}
        <Button
          variant="outline"
          disabled={fakeJob.state !== "running"}
          onclick={() => fakeJob.pause()}><Pause />Pause</Button
        >
      {/if}
      <Button variant="destructive" disabled={!fakeJob.active} onclick={() => fakeJob.stop()}
        ><Square />Stop</Button
      >
    </div>
  {/if}
</section>
