<script lang="ts">
  import { Cog, Flag, Flame, Plug } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Popover from "#lib/components/ui/popover/index.js";
  import { jobSetup } from "#lib/gcode/job-setup.svelte.js";
  import { workspace } from "#lib/shell/workspace.svelte.js";
  import { PREVIEW_UNAVAILABLE } from "./adapter.js";
  import { jogPopoverState, machineChip, NOT_READY, type ChipTone } from "./chip.js";
  import { machine } from "./connection.svelte.js";
  import { machineControl as control } from "./control.svelte.js";
  import JogGrid from "./JogGrid.svelte";
  import { formatPosition, mm } from "./status.js";

  /**
   * The machine chip on the mode bar and the jog popover it opens: jog, go to
   * work origin, set the user origin and test fire from any mode
   * (docs/research/workspace-modes.md, "Jogging outside Machine").
   */

  let open = $state(false);

  const dots: Record<ChipTone, string> = {
    muted: "bg-muted-foreground/50",
    ok: "bg-emerald-500",
    busy: "bg-amber-500",
    alert: "bg-destructive",
  };

  const chip = $derived(machineChip(machine.state, machine.status));
  const position = $derived(machine.connected ? machine.status?.workPosition : null);
  const ready = $derived(jogPopoverState(control, machine, position));
  const userOrigin = $derived(jobSetup.userOrigin);

  // Closing (Escape, an outside click, Open Machine) stops a held jog; the
  // grid's own unmount does too.
  function onOpenChange(next: boolean) {
    if (!next) control.cancel();
  }

  // The job dialog's own errors stay there; only a failed save shows here.
  let originError = $state("");
  async function setUserOrigin() {
    originError = "";
    await jobSetup.setUserOrigin();
    originError = jobSetup.error;
  }

  function openMachine() {
    open = false;
    control.cancel();
    workspace.show("machine");
  }
</script>

<Popover.Root bind:open {onOpenChange}>
  <Popover.Trigger>
    {#snippet child({ props })}
      <Button
        {...props}
        variant="ghost"
        size="sm"
        data-testid="machine-chip"
        title="Machine: {chip.label}. Jog, origin and test fire"
      >
        <span aria-hidden="true" class="size-2 shrink-0 rounded-full {dots[chip.tone]}"></span>
        {chip.label}
      </Button>
    {/snippet}
  </Popover.Trigger>
  <Popover.Content align="end" class="w-80 space-y-3" aria-label="Jog">
    <div class="flex items-center justify-between gap-2">
      <h2 class="text-sm font-medium">Jog</h2>
      <span class="text-xs text-muted-foreground tabular-nums" title="Work position">
        {formatPosition(position)}
      </span>
    </div>

    {#if !machine.available}
      <p class="text-xs text-muted-foreground">{PREVIEW_UNAVAILABLE}</p>
    {:else if ready.showConnect}
      <Button
        size="sm"
        class="w-full"
        disabled={!ready.canConnect}
        title={ready.connectHint}
        onclick={() => machine.connect()}
      >
        <Plug />Connect
      </Button>
      {#if !ready.canConnect}
        <p class="text-xs text-muted-foreground">{ready.connectHint}</p>
      {/if}
      {#if machine.problem}
        <p role="alert" class="text-sm text-destructive">{machine.problem}</p>
      {/if}
    {/if}

    <JogGrid />

    <div class="space-y-1">
      <Button
        size="sm"
        variant="outline"
        class="w-full"
        disabled={!ready.setUserOrigin}
        title={ready.setUserOrigin
          ? "Make the head's position the user origin, and start jobs from it"
          : NOT_READY}
        onclick={setUserOrigin}
      >
        <Flag />Set user origin here
      </Button>
      <p class="text-xs text-muted-foreground tabular-nums">
        User origin: {userOrigin ? `X ${mm(userOrigin.x)} Y ${mm(userOrigin.y)}` : "not set"}
      </p>
    </div>

    <Button
      size="sm"
      variant="destructive"
      class="w-full"
      disabled={!ready.idle}
      title={ready.idle ? "The laser turns on. Wear eye protection." : NOT_READY}
      onclick={() => control.testFire()}
    >
      <Flame />{control.firing
        ? "Firing…"
        : `Test fire ${control.power}% · ${control.durationMs} ms`}
    </Button>

    {#if !ready.jog && machine.connected}
      <p class="text-xs text-muted-foreground">{NOT_READY}</p>
    {/if}
    {#if control.error}
      <p role="alert" class="text-sm text-destructive">{control.error}</p>
    {/if}
    {#if originError}
      <p role="alert" class="text-sm text-destructive">{originError}</p>
    {/if}

    <Button size="sm" variant="ghost" class="w-full" onclick={openMachine}>
      <Cog />Open Machine for the full controls
    </Button>
  </Popover.Content>
</Popover.Root>
