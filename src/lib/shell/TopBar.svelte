<script lang="ts">
  import { ChevronDown, Redo2, Save, Undo2 } from "@lucide/svelte";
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
  import AboutPopover from "./AboutPopover.svelte";
  import WindowControls from "./WindowControls.svelte";
  import { actionButton, documentTitle, fileMenu, recentMenu, shortcutText } from "./title-bar.js";

  /**
   * The window's title bar (the OS one is turned off): File menu, Save and
   * Undo/Redo on the left, the document title centred on the window, updates,
   * About and the window buttons on the right. Empty bar space and the title
   * drag the window and double-clicking them maximises; Tauri's drag script
   * skips buttons and anything else focusable.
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
  const title = $derived(documentTitle({ name, path }, lifecycle.dirty));
  // The side groups' own widths (each sits at its column's edge), measured to
  // keep the title centred (see below).
  let leftWidth = $state(0);
  let rightWidth = $state(0);
  const history = $derived([
    { id: "file.save", label: "Save", icon: Save, ...actionButton(registry, "file.save", "Save") },
    { id: "edit.undo", label: "Undo", icon: Undo2, ...actionButton(registry, "edit.undo", "Undo") },
    { id: "edit.redo", label: "Redo", icon: Redo2, ...actionButton(registry, "edit.redo", "Redo") },
  ]);
</script>

<!-- Three columns with equal sides, so the title sits in the middle of the
     window. The title is capped at the window width less twice the wider side,
     so on a narrow window it truncates and stays centred instead of pushing
     into the File menu or the window buttons. -->
<header
  data-tauri-drag-region="deep"
  class="grid h-11 shrink-0 grid-cols-[1fr_auto_1fr] items-center border-b bg-background select-none"
  style:--side="{Math.max(leftWidth, rightWidth)}px"
>
  <div
    class="flex h-full items-center gap-1 justify-self-start pl-2.5"
    bind:clientWidth={leftWidth}
  >
    <img src={asset("favicon.svg")} alt="" class="size-5" />
    <span class="mr-1 ml-1 text-sm font-semibold whitespace-nowrap">Beam Forge</span>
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
              <DropdownMenu.Item
                disabled={!entry.enabled}
                title={entry.detail}
                onSelect={entry.run}
              >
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
  </div>

  <Tooltip.Root>
    <Tooltip.Trigger>
      {#snippet child({ props })}
        <!-- Focusable for the path tooltip, so it opts back into dragging. -->
        <div
          {...props}
          data-tauri-drag-region="deep"
          data-testid="document-title"
          class="flex max-w-[calc(100vw_-_2*var(--side))] min-w-0 items-center justify-center gap-1.5 px-4 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <span class="truncate">{title.name}</span>
          {#if title.dirty}
            <span class="size-1.5 shrink-0 rounded-full bg-foreground/60" aria-hidden="true"></span>
            <span class="sr-only">(unsaved changes)</span>
          {/if}
        </div>
      {/snippet}
    </Tooltip.Trigger>
    <Tooltip.Content>{title.tooltip}</Tooltip.Content>
  </Tooltip.Root>

  <div class="flex h-full items-center gap-1 justify-self-end" bind:clientWidth={rightWidth}>
    <UpdateManager />
    <Separator orientation="vertical" class="mx-1 my-auto h-5" />
    <AboutPopover />
    {#if desktop}<WindowControls />{:else}<span class="w-1.5"></span>{/if}
  </div>
</header>
