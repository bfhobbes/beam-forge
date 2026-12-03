<script lang="ts">
  // PROTOTYPE (#67): the second row under the title bar. Modes on the left;
  // the job strip, machine chip (jog popover), estimate, Frame and Run on the right.
  import {
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Crosshair,
    Cpu,
    Eye,
    Flame,
    Frame,
    House,
    Move,
    Pause,
    PenTool,
    Play,
    Square,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Popover from "#lib/components/ui/popover/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { machine } from "#lib/machine/connection.svelte.js";
  import JobTimeEstimate from "#lib/toolpath/JobTimeEstimate.svelte";
  import { clock, fakeJob, fakeToolpath, MODES, workspace, type Mode } from "./modes.svelte.js";

  let { project }: { project: string } = $props();
  const icons: Record<Mode, typeof Eye> = { prepare: PenTool, preview: Eye, machine: Cpu };

  let notice = $state("");
  function flash(text: string) {
    notice = text;
    setTimeout(() => (notice = ""), 2500);
  }

  function run() {
    try {
      fakeJob.start(project, fakeToolpath(editor.doc));
      if (workspace.autoSwitch) workspace.go("machine");
    } catch (cause) {
      flash(cause instanceof Error ? cause.message : String(cause));
    }
  }

  // The jog popover's fake head position.
  let pos = $state({ x: 0, y: 0 });
  let step = $state(10);
  const jog = (dx: number, dy: number) => (pos = { x: pos.x + dx * step, y: pos.y + dy * step });
</script>

<nav
  aria-label="Workspace modes"
  class="flex h-10 shrink-0 items-center gap-1 border-b bg-muted/30 px-2"
>
  {#each MODES as mode (mode.id)}
    {@const Icon = icons[mode.id]}
    <button
      class={[
        "flex h-8 items-center gap-1.5 rounded-md px-3 text-sm",
        workspace.mode === mode.id
          ? "bg-primary text-primary-foreground"
          : "text-muted-foreground hover:bg-accent hover:text-foreground",
      ]}
      aria-current={workspace.mode === mode.id ? "page" : undefined}
      title="{mode.label} (Ctrl+{mode.key})"
      onclick={() => workspace.go(mode.id)}
    >
      <Icon class="size-4" />{mode.label}
      {#if mode.id === "machine" && fakeJob.active && workspace.mode !== "machine"}
        <span class="size-2 animate-pulse rounded-full bg-orange-500" aria-label="Job running"
        ></span>
      {/if}
    </button>
  {/each}

  {#if notice}<span class="ml-3 text-xs text-muted-foreground">{notice}</span>{/if}

  <div class="ml-auto flex items-center gap-1.5">
    {#if fakeJob.active && workspace.mode !== "machine"}
      <!-- The compact job strip, in Prepare and Preview while a job runs. -->
      <div class="flex h-8 items-center gap-2 rounded-md border bg-background px-2 text-xs">
        <button
          class="flex items-center gap-2 hover:underline"
          title="Open Machine"
          onclick={() => workspace.go("machine")}
        >
          <span class="max-w-28 truncate font-medium">{fakeJob.name}</span>
          <span class="h-1.5 w-24 overflow-hidden rounded-full bg-muted">
            <span class="block h-full bg-primary" style:width="{fakeJob.fraction * 100}%"></span>
          </span>
          <span class="tabular-nums">{Math.round(fakeJob.fraction * 100)}%</span>
          <span class="text-muted-foreground tabular-nums">~{clock(fakeJob.remaining)} left</span>
        </button>
        {#if fakeJob.state === "paused"}
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label="Resume"
            onclick={() => fakeJob.resume()}><Play /></Button
          >
        {:else}
          <Button size="icon-xs" variant="ghost" aria-label="Pause" onclick={() => fakeJob.pause()}
            ><Pause /></Button
          >
        {/if}
        <Button size="icon-xs" variant="ghost" aria-label="Stop" onclick={() => fakeJob.stop()}
          ><Square /></Button
        >
      </div>
    {/if}

    <Popover.Root>
      <Popover.Trigger>
        {#snippet child({ props })}
          <Button {...props} variant="ghost" size="sm" title="Machine: jog, origin, test fire">
            <span
              class={[
                "size-2 rounded-full",
                machine.connected ? "bg-green-500" : "bg-muted-foreground/40",
              ]}
            ></span>
            {machine.connected ? "Idle" : "Not connected"}
            <Move class="text-muted-foreground" />
          </Button>
        {/snippet}
      </Popover.Trigger>
      <Popover.Content class="w-64 space-y-3" align="end">
        <div class="flex items-baseline justify-between text-xs">
          <span class="font-medium">Jog</span>
          <span class="text-muted-foreground tabular-nums">
            X {pos.x.toFixed(1)} Y {pos.y.toFixed(1)} mm
          </span>
        </div>
        <div class="grid grid-cols-3 gap-1">
          <span></span>
          <Button variant="outline" size="sm" aria-label="Y+" onclick={() => jog(0, 1)}
            ><ArrowUp /></Button
          >
          <span></span>
          <Button variant="outline" size="sm" aria-label="X-" onclick={() => jog(-1, 0)}
            ><ArrowLeft /></Button
          >
          <Button
            variant="outline"
            size="sm"
            aria-label="Go to origin"
            onclick={() => (pos = { x: 0, y: 0 })}><House /></Button
          >
          <Button variant="outline" size="sm" aria-label="X+" onclick={() => jog(1, 0)}
            ><ArrowRight /></Button
          >
          <span></span>
          <Button variant="outline" size="sm" aria-label="Y-" onclick={() => jog(0, -1)}
            ><ArrowDown /></Button
          >
          <span></span>
        </div>
        <div class="flex gap-1" role="group" aria-label="Step">
          {#each [0.1, 1, 10, 50] as s (s)}
            <Button
              size="xs"
              class="flex-1"
              variant={step === s ? "secondary" : "ghost"}
              onclick={() => (step = s)}>{s}</Button
            >
          {/each}
        </div>
        <div class="flex gap-1">
          <Button size="sm" variant="outline" class="flex-1" onclick={() => flash("Origin set")}>
            <Crosshair />Set origin
          </Button>
          <Button size="sm" variant="outline" class="flex-1" onclick={() => flash("Test fire 1%")}>
            <Flame />Test fire
          </Button>
        </div>
        <Button
          size="sm"
          variant="link"
          class="h-auto p-0 text-xs"
          onclick={() => workspace.go("machine")}>Open Machine for the full controls</Button
        >
        <p class="text-[11px] text-muted-foreground">
          Prototype: fake position, no machine is moved.
        </p>
      </Popover.Content>
    </Popover.Root>

    <JobTimeEstimate />
    <Button
      variant="outline"
      size="sm"
      disabled={fakeJob.active}
      onclick={() => flash("Framing… (stays in this mode)")}
    >
      <Frame />Frame
    </Button>
    <Button size="sm" disabled={fakeJob.active} onclick={run}>
      <Play />Run
    </Button>
  </div>
</nav>
