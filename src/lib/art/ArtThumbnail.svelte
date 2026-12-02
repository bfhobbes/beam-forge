<script lang="ts">
  import type { ArtLibraryStore } from "./library.svelte.js";
  import { thumbnail } from "./thumbnail.js";

  /** An item's outline, fetched the first time it scrolls into view. */
  let { store, library, id }: { store: ArtLibraryStore; library: string; id: string } = $props();

  const loaded = $derived(store.loadedItem(library, id));
  const picture = $derived(loaded && "item" in loaded ? thumbnail(loaded.item.paths) : null);

  function whenVisible(element: Element) {
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        observer.disconnect();
        void store.item(library, id).catch(() => {});
      }
    });
    observer.observe(element);
    return () => observer.disconnect();
  }
</script>

<span {@attach whenVisible} class="flex aspect-square w-full items-center justify-center p-1.5">
  {#if picture}
    <svg viewBox={picture.viewBox} class="size-full overflow-visible" aria-hidden="true">
      <path
        d={picture.d}
        fill="none"
        stroke="currentColor"
        stroke-width="1.25"
        vector-effect="non-scaling-stroke"
        stroke-linejoin="round"
      />
    </svg>
  {:else if loaded && "error" in loaded}
    <span class="text-[10px] text-destructive" title={loaded.error}>?</span>
  {/if}
</span>
