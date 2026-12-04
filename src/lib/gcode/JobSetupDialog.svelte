<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { Frame, X } from "@lucide/svelte";
  import { actions } from "#lib/actions/registry.svelte.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { machine } from "#lib/machine/connection.svelte.js";
  import { machineJob } from "#lib/machine/job.svelte.js";
  import { blocked } from "#lib/machine/preflight.svelte.js";
  import PreflightChecklist from "#lib/machine/PreflightChecklist.svelte";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import { workspace } from "#lib/shell/workspace.svelte.js";
  import JobBounds from "./JobBounds.svelte";
  import JobPlacementControls from "./JobPlacementControls.svelte";
  import { frameLaserLabel, jobSetup as setup } from "./job-setup.svelte.js";

  /**
   * Mount once per window: the Export GCode and Start job actions, the job
   * dialog they open (start from, job origin, bounds check), and the export
   * notice.
   */
  onMount(() =>
    actions.register(
      {
        id: "file.export-gcode",
        title: "Export GCode…",
        group: "File",
        keywords: ["gcode", "nc", "save", "job", "grbl"],
        enabled: () => setup.available,
        hint: "GCode export needs the desktop app",
        run: () => setup.open("export"),
      },
      {
        id: "machine.run",
        title: "Start job…",
        group: "Machine",
        keywords: ["run", "send", "cut", "engrave", "gcode"],
        enabled: () => setup.available && machine.connected && !machineJob.active && !setup.busy,
        hint: "Connect a machine, with no job running, to start a job",
        // Preview's panel already shows the placement, so Run there skips
        // the settings step.
        run: () => void setup.startJob({ placed: workspace.mode === "preview" }),
      },
      {
        id: "machine.frame",
        title: "Frame job",
        group: "Machine",
        keywords: ["frame", "outline", "trace", "bounds", "preview", "position"],
        enabled: () => setup.canFrame,
        hint: "Connect a machine, with no job running, to frame the job",
        run: () => void setup.frame(),
      },
    ),
  );

  // Regenerate the summary when anything it depends on changes.
  const position = $derived(machine.status?.workPosition ?? null);
  const positionKey = $derived(position ? `${position.x},${position.y}` : "");
  $effect(() => {
    if (!setup.mode) return;
    void [editor.doc, machineSettings.profile, machine.connected, positionKey];
    untrack(() => void setup.refresh());
  });

  // Export notices fade on their own.
  $effect(() => {
    if (!setup.notice) return;
    const timer = setTimeout(() => (setup.notice = ""), 6000);
    return () => clearTimeout(timer);
  });

  const profile = $derived(machineSettings.profile);
  const summary = $derived(setup.summary);
  const exporting = $derived(setup.mode === "export");
  const checks = $derived(setup.checklist);
  const checksBlocked = $derived(checks !== null && blocked(checks));
  const checksWarn = $derived(checks?.some((item) => item.level === "warn") ?? false);
  const confirmLabel = $derived.by(() => {
    const anyway = summary && !summary.insideBed;
    if (exporting) return anyway ? "Export anyway…" : "Export…";
    return anyway ? "Start anyway" : "Start job";
  });
</script>

<Dialog.Root
  open={setup.mode !== null}
  onOpenChange={(open) => {
    if (!open) setup.close();
  }}
>
  <Dialog.Content class="sm:max-w-md">
    {#if checks}
      <Dialog.Header>
        <Dialog.Title>Before you start</Dialog.Title>
        <Dialog.Description>
          {checksBlocked
            ? "Fix what's marked before the job can start."
            : checksWarn
              ? "Check what's marked, then start the job."
              : "Everything checks out."}
        </Dialog.Description>
      </Dialog.Header>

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
      {#if setup.error}
        <p role="alert" class="text-sm text-destructive">{setup.error}</p>
      {/if}

      <Dialog.Footer>
        <Button variant="outline" disabled={setup.busy} onclick={() => setup.back()}>Back</Button>
        <Button
          variant={checksWarn ? "destructive" : "default"}
          disabled={!setup.canConfirm}
          onclick={() => void setup.confirm()}
        >
          {checksWarn ? "Start anyway" : "Start job"}
        </Button>
      </Dialog.Footer>
    {:else}
      <Dialog.Header>
        <Dialog.Title>{exporting ? "Export GCode" : "Start job"}</Dialog.Title>
        <Dialog.Description>
          {#if profile}
            GCode for {profile.name}.
          {:else}
            No machine profile yet, so this uses GRBL defaults ($30=1000, 200 × 200 mm bed). Connect
            once to read the machine's settings.
          {/if}
        </Dialog.Description>
      </Dialog.Header>

      <JobPlacementControls framing={exporting || !machine.connected ? "none" : "button"} />

      {#if setup.problem}
        <p role="status" class="text-sm text-muted-foreground">{setup.problem}</p>
      {:else if summary}
        <JobBounds {summary} />
      {/if}

      {#if !exporting && !machine.connected}
        <p class="text-sm text-muted-foreground">Connect to a machine to start the job.</p>
      {/if}
      {#if setup.error}
        <p role="alert" class="text-sm text-destructive">{setup.error}</p>
      {/if}

      <Dialog.Footer>
        <Button variant="outline" disabled={setup.busy} onclick={() => setup.close()}>
          Cancel
        </Button>
        <Button
          variant={summary && !summary.insideBed ? "destructive" : "default"}
          disabled={!setup.canConfirm}
          onclick={() => void setup.confirm()}
        >
          {confirmLabel}
        </Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>

{#if setup.notice}
  <div
    role="status"
    class="fixed bottom-10 left-16 z-40 flex max-w-md items-start gap-2 rounded-md border bg-popover px-3 py-2 text-sm text-popover-foreground shadow-md"
  >
    <span class="min-w-0 flex-1 break-all">{setup.notice}</span>
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label="Dismiss"
      class="-mr-1"
      onclick={() => (setup.notice = "")}
    >
      <X />
    </Button>
  </div>
{/if}
