<script lang="ts">
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Separator } from "#lib/components/ui/separator/index.js";
  import UpdateManager from "#lib/desktop/UpdateManager.svelte";
  import { lifecycle } from "#lib/desktop/lifecycle.svelte.js";
  import { desktop } from "#lib/desktop/platform.js";
  import { asset } from "$app/paths";
  import AboutPopover from "./AboutPopover.svelte";

  let { project = "Untitled" }: { project?: string } = $props();
</script>

<header class="flex h-11 shrink-0 items-center gap-2 border-b bg-background px-2.5">
  <img src={asset("favicon.svg")} alt="" class="size-5" />
  <span class="text-sm font-semibold">Beam Forge</span>
  {#if !desktop}<Badge variant="outline">Browser preview</Badge>{/if}
  <Separator orientation="vertical" class="mx-1 my-auto h-5" />
  <span class="flex min-w-0 items-center gap-1.5 text-sm">
    <span class="truncate">{project}</span>
    {#if lifecycle.dirty}
      <span class="size-1.5 rounded-full bg-foreground/60" aria-hidden="true"></span>
      <span class="sr-only">(unsaved changes)</span>
    {/if}
  </span>

  <div class="ml-auto flex items-center gap-1">
    <UpdateManager />
    <Separator orientation="vertical" class="mx-1 my-auto h-5" />
    <AboutPopover />
  </div>
</header>
