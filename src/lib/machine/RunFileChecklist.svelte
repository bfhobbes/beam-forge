<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { machineJob as job } from "./job.svelte.js";
  import { blocked } from "./preflight.svelte.js";
  import PreflightChecklist from "./PreflightChecklist.svelte";

  /**
   * Mount once per window: the pre-run checklist "Run file…" shows when a
   * picked file's checks don't all pass (or it is always shown).
   */
  const pending = $derived(job.fileChecklist);
  const checksBlocked = $derived(pending !== null && blocked(pending.items));
  const checksWarn = $derived(pending?.items.some((item) => item.level === "warn") ?? false);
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

      <PreflightChecklist items={pending.items} />

      <Dialog.Footer>
        <Button variant="outline" disabled={job.starting} onclick={() => job.cancelFile()}>
          Cancel
        </Button>
        <Button
          variant={checksWarn ? "destructive" : "default"}
          disabled={checksBlocked || job.starting}
          onclick={() => void job.startFile()}
        >
          {checksWarn ? "Start anyway" : "Start job"}
        </Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
