<script lang="ts">
  import { ChevronDown, Crosshair, Play, Plus, Redo2, Save, Undo2 } from "@lucide/svelte";
  import { actions as registry } from "#lib/actions/registry.svelte.js";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
  import { Separator } from "#lib/components/ui/separator/index.js";
  import * as Tooltip from "#lib/components/ui/tooltip/index.js";
  import UpdateManager from "#lib/desktop/UpdateManager.svelte";
  import { lifecycle } from "#lib/desktop/lifecycle.svelte.js";
  import { desktop } from "#lib/desktop/platform.js";
  import { asset } from "$app/paths";
  import JobTimeEstimate from "#lib/toolpath/JobTimeEstimate.svelte";
  import AboutPopover from "./AboutPopover.svelte";
  import WindowControls from "./WindowControls.svelte";
  import { actionButton, fileMenu, projectTab, recentMenu, shortcutText } from "./title-bar.js";

  /**
   * The window's title bar (the OS one is turned off): File menu, Save,
   * Undo/Redo and the project tab on the left; updates, About and the window
   * buttons on the right. Empty bar space drags the window and double-clicking
   * it maximises; Tauri's drag script skips buttons, tabs and anything focusable.
   */
  let {
    name = "Untitled",
    path = null,
    recent = [],
  }: {
    name?: string;
    path?: string | null;
    recent?: readonly { name: string; path: string }[];
  } = $props();

  const menu = $derived(fileMenu(registry));
  const recentEntries = $derived(recentMenu(registry, recent));
  const tab = $derived(projectTab({ name, path }, lifecycle.dirty));
  const history = $derived([
    { id: "file.save", label: "Save", icon: Save, ...actionButton(registry, "file.save", "Save") },
    { id: "edit.undo", label: "Undo", icon: Undo2, ...actionButton(registry, "edit.undo", "Undo") },
    { id: "edit.redo", label: "Redo", icon: Redo2, ...actionButton(registry, "edit.redo", "Redo") },
  ]);
  const newProject = $derived(actionButton(registry, "file.new", "New project"));

  // Both actions are registered by JobSetupDialog: `machine.frame` frames the
  // job, `machine.run` opens the job dialog.
  const buttons = [
    { id: "machine.frame", label: "Frame", icon: Crosshair, variant: "outline" },
    { id: "machine.run", label: "Run", icon: Play, variant: "default" },
  ] as const;
</script>

<header
  data-tauri-drag-region="deep"
  class="flex h-11 shrink-0 items-center gap-1 border-b bg-background pl-2.5 select-none"
>
  <img src={asset("favicon.svg")} alt="" class="size-5" />
  <span class="mr-1 ml-1 text-sm font-semibold">Beam Forge</span>
  {#if !desktop}<Badge variant="outline">Browser preview</Badge>{/if}

  <DropdownMenu.Root>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <Button {...props} variant="ghost" size="sm">File<ChevronDown /></Button>
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Content align="start" class="w-56">
      {#each menu as entry (entry.id)}
        <DropdownMenu.Item disabled={!entry.enabled} title={entry.detail} onSelect={entry.run}>
          {entry.label}
          {#if entry.shortcut}
            <DropdownMenu.Shortcut
              >{shortcutText(entry.shortcut, registry.mac)}</DropdownMenu.Shortcut
            >
          {/if}
        </DropdownMenu.Item>
      {/each}
      {#if recentEntries.length}
        <DropdownMenu.Separator />
        <DropdownMenu.Group>
          <DropdownMenu.Label class="text-xs text-muted-foreground">Recent</DropdownMenu.Label>
          {#each recentEntries as entry (entry.id)}
            <DropdownMenu.Item disabled={!entry.enabled} title={entry.detail} onSelect={entry.run}>
              <span class="truncate">{entry.label}</span>
            </DropdownMenu.Item>
          {/each}
        </DropdownMenu.Group>
      {/if}
    </DropdownMenu.Content>
  </DropdownMenu.Root>

  {#each history as button (button.id)}
    <Tooltip.Root>
      <!-- Disabled buttons get no pointer events, so the tooltip hangs off a
           wrapper, which must not drag the window either. -->
      <Tooltip.Trigger>
        {#snippet child({ props })}
          <span {...props} data-tauri-drag-region="false">
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={button.label}
              disabled={!button.enabled}
              onclick={button.run}
            >
              <button.icon />
            </Button>
          </span>
        {/snippet}
      </Tooltip.Trigger>
      <Tooltip.Content>{button.tooltip}</Tooltip.Content>
    </Tooltip.Root>
  {/each}

  <Separator orientation="vertical" class="mx-1 my-auto h-5" />
  <div role="tablist" aria-label="Projects" class="flex h-full min-w-0 items-end">
    <Tooltip.Root>
      <Tooltip.Trigger>
        {#snippet child({ props })}
          <div
            {...props}
            role="tab"
            aria-selected="true"
            tabindex="0"
            data-testid="project-tab"
            class="-mb-px flex h-9 max-w-64 min-w-0 items-center gap-1.5 rounded-t-md border border-b-background bg-muted/40 px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            <span class="truncate">{tab.name}</span>
            {#if tab.dirty}
              <span class="size-1.5 shrink-0 rounded-full bg-foreground/60" aria-hidden="true"
              ></span>
              <span class="sr-only">(unsaved changes)</span>
            {/if}
          </div>
        {/snippet}
      </Tooltip.Trigger>
      <Tooltip.Content>{tab.tooltip}</Tooltip.Content>
    </Tooltip.Root>
  </div>
  <Tooltip.Root>
    <Tooltip.Trigger>
      {#snippet child({ props })}
        <span {...props} data-tauri-drag-region="false">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="New project"
            disabled={!newProject.enabled}
            onclick={newProject.run}
          >
            <Plus />
          </Button>
        </span>
      {/snippet}
    </Tooltip.Trigger>
    <Tooltip.Content>{newProject.tooltip}</Tooltip.Content>
  </Tooltip.Root>

  <div class="ml-auto flex h-full items-center gap-1 pl-4">
    <UpdateManager />
    <JobTimeEstimate />
    {#each buttons as button (button.id)}
      {@const action = registry.get(button.id)}
      {@const enabled = action ? registry.enabled(action) : false}
      <Tooltip.Root>
        <!-- Disabled buttons get no pointer events, so the tooltip hangs off a wrapper. -->
        <Tooltip.Trigger>
          {#snippet child({ props })}
            <span {...props} data-tauri-drag-region="false">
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
        <Tooltip.Content>{enabled ? action?.title : action?.hint}</Tooltip.Content>
      </Tooltip.Root>
    {/each}
    <Separator orientation="vertical" class="mx-1 my-auto h-5" />
    <AboutPopover />
    {#if desktop}<WindowControls />{:else}<span class="w-1.5"></span>{/if}
  </div>
</header>
