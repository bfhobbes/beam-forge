<script lang="ts">
  import type { JobEstimate } from "#lib/bindings/plan/JobEstimate.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { clock } from "./timeline.js";

  /** Each layer's share of the estimated job time, in its colour. */
  let { estimate }: { estimate: JobEstimate } = $props();

  const layerOf = (id: string) => editor.doc.layers.find((layer) => layer.id === id);
</script>

<ul class="space-y-0.5 tabular-nums">
  {#each estimate.layers as layer, index (index)}
    {@const cut = layerOf(layer.layerId)}
    <li class="flex items-center gap-2">
      <span
        class="size-2 shrink-0 rounded-full"
        style:background-color={cut?.color ?? "currentColor"}
        aria-hidden="true"
      ></span>
      <span class="flex-1 truncate">{cut?.name ?? layer.layerId}</span>
      <span>{clock(layer.seconds)}</span>
    </li>
  {/each}
</ul>
