<script lang="ts">
  import type { ComponentProps } from "svelte";
  import * as Tooltip from "#lib/components/ui/tooltip/index.js";
  import TopBar from "./TopBar.svelte";

  /** TopBar inside the tooltip provider the page gives it, for render tests. */
  let props: ComponentProps<typeof TopBar> = $props();
</script>

<Tooltip.Provider><TopBar {...props} /></Tooltip.Provider>
