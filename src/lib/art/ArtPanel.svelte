<script lang="ts">
  import BookmarkPlusIcon from "@lucide/svelte/icons/bookmark-plus";
  import FolderPlusIcon from "@lucide/svelte/icons/folder-plus";
  import Grid3x3Icon from "@lucide/svelte/icons/grid-3x3";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import XIcon from "@lucide/svelte/icons/x";
  import { onMount } from "svelte";
  import type { ArtItemInfo } from "#lib/bindings/art/ArtItemInfo.js";
  import { canvasTarget } from "#lib/canvas/canvas-target.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import type { Point } from "#lib/document/model.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import { testGrid } from "#lib/test-grid/generator.svelte.js";
  import { textEditing } from "#lib/text/text-editing.svelte.js";
  import ArtThumbnail from "./ArtThumbnail.svelte";
  import { artDialog } from "./dialog.svelte.js";
  import { artLibrary as store } from "./library.svelte.js";

  /**
   * The art library: a searchable grid of art by library and category.
   * Clicking an item places it in the middle of the canvas; dragging it
   * onto the canvas places it where it is dropped.
   */

  /** How far (CSS px) the pointer moves before a press becomes a drag. */
  const DRAG_START = 4;

  interface Drag {
    library: string;
    item: ArtItemInfo;
    pointer: number;
    from: Point;
    at: Point;
    moved: boolean;
  }

  let drag = $state.raw<Drag | null>(null);
  /** Set when a drag ends, so the click the browser sends after it is ignored. */
  let dragged = false;
  /** The library or item (`library/id`) whose delete button was pressed once. */
  let confirming = $state<string | null>(null);

  onMount(() => void store.load());

  const sections = $derived(store.sections);
  const empty = $derived(store.loaded && sections.length === 0);

  function centre(): Point {
    const bed = machineSettings.bed;
    return canvasTarget.centre() ?? { x: bed.width / 2, y: bed.height / 2 };
  }

  function click(library: string, item: ArtItemInfo) {
    if (dragged) {
      dragged = false;
      return;
    }
    void store.place(library, item.id, centre());
  }

  function down(event: PointerEvent, library: string, item: ArtItemInfo) {
    if (event.button !== 0) return;
    dragged = false;
    const at = { x: event.clientX, y: event.clientY };
    drag = { library, item, pointer: event.pointerId, from: at, at, moved: false };
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.pointer) return;
    const at = { x: event.clientX, y: event.clientY };
    const moved = drag.moved || Math.hypot(at.x - drag.from.x, at.y - drag.from.y) >= DRAG_START;
    drag = { ...drag, at, moved };
  }

  function up(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.pointer) return;
    const { library, item, moved } = drag;
    drag = null;
    if (!moved) return; // a click: `click` places it
    dragged = true;
    const target = canvasTarget.worldAt({ x: event.clientX, y: event.clientY });
    if (target) void store.place(library, item.id, target);
  }

  function cancel() {
    drag = null;
  }

  async function remove(kind: "library" | "item", library: string, id = "") {
    const key = `${library}/${id}`;
    if (confirming !== key) {
      confirming = key;
      return;
    }
    confirming = null;
    if (kind === "library") await store.deleteLibrary(library);
    else await store.deleteItem(library, id);
  }
</script>

<section aria-label="Art library" class="flex flex-col gap-3">
  <div class="relative">
    <SearchIcon
      class="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
    />
    <Input
      type="search"
      aria-label="Search art"
      placeholder="Search art…"
      class="h-8 pl-7 text-sm"
      bind:value={store.query}
    />
  </div>

  {#if store.available}
    <div class="flex gap-1.5">
      <Button
        variant="outline"
        size="sm"
        class="flex-1"
        title="Copy SVG or DXF files, or a folder of them, into an art library"
        onclick={() => artDialog.open("add")}
      >
        <FolderPlusIcon />Add art…
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="flex-1"
        disabled={!store.canSaveSelection}
        title={store.canSaveSelection
          ? "Keep the selected objects in an art library"
          : "Select something to save"}
        onclick={() => artDialog.open("save")}
      >
        <BookmarkPlusIcon />Save selection…
      </Button>
    </div>
  {:else}
    <p role="status" class="text-xs text-muted-foreground">
      Browser preview: the art library needs the desktop app (npm run desktop:dev).
    </p>
  {/if}

  {#if store.notice}
    <div
      role={store.notice.kind === "error" ? "alert" : "status"}
      class={[
        "flex items-start gap-1 text-xs",
        store.notice.kind === "error" ? "text-destructive" : "text-muted-foreground",
      ]}
    >
      <p class="min-w-0 flex-1">{store.notice.text}</p>
      <button
        type="button"
        aria-label="Dismiss"
        class="shrink-0 rounded p-0.5 hover:bg-muted"
        onclick={() => store.dismiss()}
      >
        <XIcon class="size-3" />
      </button>
    </div>
  {/if}

  {#if store.available && !store.loaded && !store.notice}
    <p role="status" class="text-xs text-muted-foreground">Loading art…</p>
  {:else if empty && store.query.trim()}
    <p class="text-xs text-muted-foreground">No art matches “{store.query.trim()}”.</p>
  {/if}

  {#each sections as section (section.library.id)}
    {@const library = section.library}
    <section aria-label={library.name} class="flex flex-col gap-2">
      <header class="flex items-center gap-1">
        <h3 class="min-w-0 flex-1 truncate text-xs font-semibold tracking-wide uppercase">
          {library.name}
        </h3>
        {#if !library.builtIn}
          {@const armed = confirming === `${library.id}/`}
          <Button
            variant={armed ? "destructive" : "ghost"}
            size="sm"
            class="h-6 px-1.5 text-xs"
            title={armed ? "Click again to delete this library" : "Delete this library"}
            aria-label={armed ? `Confirm deleting ${library.name}` : `Delete ${library.name}`}
            onclick={() => remove("library", library.id)}
            onblur={() => armed && (confirming = null)}
          >
            <Trash2Icon />{armed ? "Delete library?" : ""}
          </Button>
        {/if}
      </header>
      {#if library.items.length === 0}
        <p class="text-xs text-muted-foreground">No items yet.</p>
      {/if}
      {#each section.categories as category (category.name)}
        <div class="flex flex-col gap-1">
          {#if category.name}<h4 class="text-xs text-muted-foreground">{category.name}</h4>{/if}
          <ul class="grid grid-cols-[repeat(auto-fill,minmax(4.5rem,1fr))] gap-1.5">
            {#each category.items as item (item.id)}
              {@const armed = confirming === `${library.id}/${item.id}`}
              <li class="group relative">
                <button
                  type="button"
                  class="flex w-full touch-none flex-col items-center rounded-md border bg-background text-foreground hover:border-primary hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                  title="{item.name}: click to place in view, or drag onto the canvas"
                  onclick={() => click(library.id, item)}
                  onpointerdown={(event) => down(event, library.id, item)}
                  onpointermove={move}
                  onpointerup={up}
                  onpointercancel={cancel}
                  onlostpointercapture={cancel}
                >
                  <ArtThumbnail {store} library={library.id} id={item.id} />
                  <span class="w-full truncate px-1 pb-1 text-center text-[11px]">{item.name}</span>
                </button>
                {#if !library.builtIn}
                  <button
                    type="button"
                    class={[
                      "absolute top-0.5 right-0.5 rounded p-0.5 opacity-0 group-hover:opacity-100 focus-visible:opacity-100",
                      armed
                        ? "bg-destructive text-white opacity-100"
                        : "bg-background/80 text-muted-foreground hover:text-destructive",
                    ]}
                    title={armed ? "Click again to delete" : `Delete ${item.name}`}
                    aria-label={armed ? `Confirm deleting ${item.name}` : `Delete ${item.name}`}
                    onclick={() => remove("item", library.id, item.id)}
                    onblur={() => armed && (confirming = null)}
                  >
                    <Trash2Icon class="size-3" />
                  </button>
                {/if}
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </section>
  {/each}
  {#if testGrid.available}
    <Button
      size="sm"
      variant="outline"
      class="w-full"
      title="Add a speed × power grid to the design, to find settings for a material"
      onclick={() => void testGrid.open(textEditing.defaults.fontFamily)}
    >
      <Grid3x3Icon />Material test grid…
    </Button>
  {/if}
</section>

{#if drag?.moved}
  <div
    aria-hidden="true"
    class="pointer-events-none fixed z-50 w-16 -translate-x-1/2 -translate-y-1/2 rounded-md border bg-background/90 text-foreground shadow-md"
    style:left="{drag.at.x}px"
    style:top="{drag.at.y}px"
  >
    <ArtThumbnail {store} library={drag.library} id={drag.item.id} />
  </div>
{/if}
