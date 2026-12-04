<script lang="ts">
  import { Cog, Crosshair, Eye, PencilRuler, Play } from "@lucide/svelte";
  import ShortcutKeys from "#lib/actions/ShortcutKeys.svelte";
  import { actions as registry } from "#lib/actions/registry.svelte.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ToggleGroup from "#lib/components/ui/toggle-group/index.js";
  import * as Tooltip from "#lib/components/ui/tooltip/index.js";
  import { innerWidth } from "svelte/reactivity/window";
  import { machineJob } from "#lib/machine/job.svelte.js";
  import JogPopover from "#lib/machine/JogPopover.svelte";
  import JobTimeEstimate from "#lib/toolpath/JobTimeEstimate.svelte";
  import { JobStrip, NARROW_WINDOW } from "./job-strip.svelte.js";
  import JobStripView from "./JobStrip.svelte";
  import {
    modeActionId,
    WORKSPACE_MODES,
    workspace,
    type WorkspaceMode,
  } from "./workspace.svelte.js";

  /**
   * The row under the top bar: the workspace modes on the left; the job
   * strip (while a job runs outside Machine), the machine chip (opening the
   * jog popover), the job estimate, Frame and Run on the right. Not a window
   * drag region.
   */

  const strip = new JobStrip({
    workspace,
    job: machineJob,
    width: () => innerWidth.current ?? NARROW_WINDOW,
  });

  const icons = { prepare: PencilRuler, preview: Eye, machine: Cog } as const;

  // Both actions are registered by JobSetupDialog: `machine.frame` frames the
  // job, `machine.run` opens the job dialog.
  const buttons = [
    { id: "machine.frame", label: "Frame", icon: Crosshair, variant: "outline" },
    { id: "machine.run", label: "Run", icon: Play, variant: "default" },
  ] as const;
</script>

<div
  data-testid="mode-bar"
  class="flex h-10 shrink-0 items-center gap-2 border-b bg-background px-2.5"
>
  <ToggleGroup.Root
    type="single"
    size="sm"
    spacing={1}
    aria-label="Workspace mode"
    bind:value={() => workspace.mode, (value) => value && workspace.show(value as WorkspaceMode)}
  >
    {#each WORKSPACE_MODES as mode (mode.id)}
      {@const Icon = icons[mode.id]}
      {@const shortcut = registry.get(modeActionId(mode.id))?.shortcut}
      <Tooltip.Root>
        <Tooltip.Trigger>
          {#snippet child({ props })}
            <ToggleGroup.Item
              {...props}
              value={mode.id}
              class="px-3 data-[state=on]:bg-primary data-[state=on]:text-primary-foreground data-[state=on]:hover:bg-primary/90"
            >
              <Icon />{mode.label}
              {#if mode.id === "machine" && strip.dot}
                <span
                  data-testid="job-running-dot"
                  class="size-1.5 rounded-full bg-primary in-data-[state=on]:bg-primary-foreground"
                ></span>
                <span class="sr-only">(job running)</span>
              {/if}
            </ToggleGroup.Item>
          {/snippet}
        </Tooltip.Trigger>
        <Tooltip.Content>
          {mode.title}
          {#if shortcut}<ShortcutKeys {shortcut} class="ml-1" />{/if}
        </Tooltip.Content>
      </Tooltip.Root>
    {/each}
  </ToggleGroup.Root>

  <div class="ml-auto flex min-w-0 items-center gap-1">
    <JobStripView {strip} />
    <JogPopover />
    <JobTimeEstimate />
    {#each buttons as button (button.id)}
      {@const action = registry.get(button.id)}
      {@const enabled = action ? registry.enabled(action) : false}
      <Tooltip.Root>
        <!-- Disabled buttons get no pointer events, so the tooltip hangs off a wrapper. -->
        <Tooltip.Trigger>
          {#snippet child({ props })}
            <span {...props}>
              <Button
                variant={button.variant}
                size="sm"
                disabled={!enabled}
                onclick={() => registry.run(button.id)}
              >
                <button.icon />{button.label}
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
</div>
