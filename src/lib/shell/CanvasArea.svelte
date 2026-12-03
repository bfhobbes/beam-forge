<script lang="ts">
  import Magnet from "@lucide/svelte/icons/magnet";
  import PaintBucket from "@lucide/svelte/icons/paint-bucket";
  import { onMount, untrack } from "svelte";
  import { actions } from "#lib/actions/registry.svelte.js";
  import DesignCanvas from "#lib/canvas/DesignCanvas.svelte";
  import { MISSING_LAYER_COLOR } from "#lib/canvas/scene.js";
  import { viewPrefs } from "#lib/canvas/view-prefs.svelte.js";
  import { Toggle } from "#lib/components/ui/toggle/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import type { Point } from "#lib/document/model.js";
  import ToolpathBar from "#lib/toolpath/ToolpathBar.svelte";
  import { toolpathPreview as preview } from "#lib/toolpath/preview.svelte.js";
  import type { ToolpathDrawing } from "#lib/toolpath/render.js";
  import { fontList } from "#lib/text/fonts.svelte.js";
  import { textEditing } from "#lib/text/text-editing.svelte.js";
  import { shapeTool, type ToolId } from "./tools.js";
  import { workspace } from "./workspace.svelte.js";

  /**
   * The canvas region, mounted in every workspace mode so zoom and pan
   * survive switching. Prepare edits the design; Preview shows its toolpath
   * with the playback bar docked below; Machine shows the design read-only,
   * or the running job's toolpath. `cursor` is the pointer's position on the
   * bed in mm. After a drawing tool finishes a shape, `tool` goes back to select.
   */
  let {
    tool = $bindable("select"),
    cursor = $bindable(null),
  }: { tool?: ToolId; cursor?: Point | null } = $props();

  const drawing = $derived.by((): ToolpathDrawing | null => {
    const { timeline, progress } = preview;
    if (!workspace.showsToolpath || !timeline || !progress) return null;
    const colors = timeline.layers.map(
      (layer) =>
        editor.doc.layers.find((candidate) => candidate.id === layer.layerId)?.color ??
        MISSING_LAYER_COLOR,
    );
    return { timeline, colors, progress };
  });

  // Fonts load when the text tool is first picked, so new text starts in an installed family.
  $effect(() => {
    if (tool !== "text") return;
    void fontList
      .load()
      .then(() => textEditing.useInstalledFamily(fontList.families.map((family) => family.name)));
  });

  // Leaving the text tool or Prepare ends typing; double-click editing is select-tool work.
  $effect(() => {
    if (!workspace.editing || (tool !== "text" && tool !== "select"))
      untrack(() => textEditing.finish());
  });

  onMount(() =>
    actions.register(
      {
        id: "view.toggle-fills",
        title: "Show or hide fills",
        group: "View",
        keywords: ["fill", "shade", "solid", "preview"],
        run: () => viewPrefs.setShowFills(!viewPrefs.showFills),
      },
      {
        id: "view.toggle-snapping",
        title: "Turn snapping on or off",
        group: "View",
        keywords: ["snap", "guides", "align", "smart guides", "magnet"],
        run: () => viewPrefs.setSnapping(!viewPrefs.snapping),
      },
      {
        id: "view.toggle-grid-snapping",
        title: "Turn snapping to the grid on or off",
        group: "View",
        keywords: ["snap", "grid"],
        run: () => viewPrefs.setSnapToGrid(!viewPrefs.snapToGrid),
      },
    ),
  );
</script>

<section aria-label="Canvas" data-tool={tool} class="flex h-full flex-col bg-muted/40">
  <div class="relative min-h-0 flex-1">
    <DesignCanvas
      bed={machineSettings.bed}
      editing={workspace.editing}
      selecting={tool === "select" && workspace.editing}
      drawing={workspace.editing ? shapeTool(tool) : null}
      ondrawn={() => (tool = "select")}
      toolpath={drawing}
      texting={tool === "text" && workspace.editing}
      onspacetap={() => actions.run("view.toolpath-play")}
      showFills={viewPrefs.showFills}
      snapping={viewPrefs.snapping}
      snapToGrid={viewPrefs.snapToGrid}
      bind:cursor
    />
    {#if workspace.editing}
      <div class="absolute top-7 right-2 flex gap-2">
        <Toggle
          variant="outline"
          size="sm"
          class="bg-background px-3"
          title="Shade the shapes on Fill layers"
          bind:pressed={() => viewPrefs.showFills, (value) => viewPrefs.setShowFills(value)}
        >
          <PaintBucket />
          Fills
        </Toggle>
        <Toggle
          variant="outline"
          size="sm"
          class="bg-background px-3"
          title="Snap to objects, the bed and the grid (hold Ctrl to drag freely)"
          bind:pressed={() => viewPrefs.snapping, (value) => viewPrefs.setSnapping(value)}
        >
          <Magnet />
          Snap
        </Toggle>
      </div>
    {/if}
  </div>
  <div class:hidden={!workspace.showsToolpath}>
    <ToolpathBar />
  </div>
</section>
