<script lang="ts">
  import { Frame } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { frameLaserLabel, jobSetup } from "#lib/gcode/job-setup.svelte.js";
  import { machineJob as job } from "./job.svelte.js";
  import { blocked } from "./preflight.svelte.js";
  import PreflightChecklist from "./PreflightChecklist.svelte";
  import { machineSettings } from "./settings.svelte.js";

  /**
   * Mount once per window: the pre-run checklist "Run file…" shows when a
   * picked file's checks don't all pass (or it is always shown), with Frame
   * to trace the file on the bed first.
   */
  const pending = $derived(job.fileChecklist);
  const checksBlocked = $derived(pending !== null && blocked(pending.items));
  const checksWarn = $derived(pending?.items.some((item) => item.level === "warn") ?? false);
  const profile = $derived(machineSettings.profile);
  const frameTitle = $derived(
    pending?.frameRefusal ?? "Trace the file's outline on the bed, where it will run",
  );

  function frame(): void {
    void job.frameFile(jobSetup.frameShape);
  }
</script>

<Dialog.Root
  open={pending !== null}
  onOpenChange={(open) => {
    if (!open) job.cancelFile();
  }}
>
  <Dialog.Content class="sm:max-w-md">
    {#if pending}
      <Dialog.Header>
        <Dialog.Title>Before you run {pending.name}</Dialog.Title>
        <Dialog.Description>
          {checksBlocked
            ? "Fix what's marked before the file can run."
            : checksWarn
              ? "Check what's marked, then run the file."
              : "Everything checks out."}
        </Dialog.Description>
      </Dialog.Header>

      <PreflightChecklist items={pending.items} askFramed>
        {#snippet action(item)}
          {#if item.id === "framed" && item.level !== "pass"}
            <Button
              size="sm"
              variant="outline"
              disabled={!job.canFrameFile}
              title={pending.frameRefusal ?? frameLaserLabel(profile)}
              onclick={frame}
            >
              <Frame />Frame now
            </Button>
          {/if}
        {/snippet}
      </PreflightChecklist>

      <div class="space-y-1.5 rounded-md border p-2 text-sm">
        <div class="flex items-center gap-3">
          <Button
            size="sm"
            variant="outline"
            disabled={!job.canFrameFile}
            title={frameTitle}
            onclick={frame}
          >
            <Frame />Frame
          </Button>
          <label class="flex items-center gap-2">
            <input
              type="checkbox"
              class="size-3.5 accent-primary"
              checked={jobSetup.frameShape === "rubberBand"}
              onchange={(event) =>
                jobSetup.setFrameShape(event.currentTarget.checked ? "rubberBand" : "box")}
            />
            Rubber band
          </label>
        </div>
        <p
          class={[
            "text-xs",
            pending.frameRefusal
              ? "text-muted-foreground"
              : profile && profile.framePower > 0
                ? "font-medium text-destructive"
                : "text-muted-foreground",
          ]}
        >
          {pending.frameRefusal ?? `${frameLaserLabel(profile)}. Change it in the machine profile.`}
        </p>
      </div>
      {#if job.error}
        <p role="alert" class="text-sm text-destructive">{job.error}</p>
      {/if}

      <Dialog.Footer>
        <Button
          variant="outline"
          disabled={job.starting || job.framing}
          onclick={() => job.cancelFile()}
        >
          Cancel
        </Button>
        <Button
          variant={checksWarn ? "destructive" : "default"}
          disabled={checksBlocked || job.starting || job.framing || job.active}
          onclick={() => void job.startFile()}
        >
          {checksWarn ? "Start anyway" : "Start job"}
        </Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
