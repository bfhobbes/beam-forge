<script lang="ts">
  import Magnet from "@lucide/svelte/icons/magnet";
  import PaintBucket from "@lucide/svelte/icons/paint-bucket";
  import { onMount, untrack } from "svelte";
  import { actions } from "#lib/actions/registry.svelte.js";
  import DesignCanvas from "#lib/canvas/DesignCanvas.svelte";
  import { viewPrefs } from "#lib/canvas/view-prefs.svelte.js";
  import { Toggle } from "#lib/components/ui/toggle/index.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import JobCard from "#lib/machine/JobCard.svelte";
  import { machineJob } from "#lib/machine/job.svelte.js";
  import { jobViewLabel } from "#lib/machine/job-view.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import type { Point } from "#lib/document/model.js";
  import ToolpathBar from "#lib/toolpath/ToolpathBar.svelte";
  import { toolpathPreview as preview } from "#lib/toolpath/preview.svelte.js";
  import { jobDrawing, layerColors } from "#lib/toolpath/job-drawing.js";
  import type { ToolpathDrawing } from "#lib/toolpath/render.js";
  import { fontList } from "#lib/text/fonts.svelte.js";
  import { textEditing } from "#lib/text/text-editing.svelte.js";
  import { shapeTool, type ToolId } from "./tools.js";
  import { workspace } from "./workspace.svelte.js";

  /**
   * The canvas region, mounted in every workspace mode so zoom and pan
   * survive switching. Prepare edits the design; Preview shows its toolpath
   * with the playback bar docked below; Machine shows the running (or last)
   * design run's toolpath, or else the design read-only, with the job card
   * docked below. `cursor` is the pointer's position on the
   * bed in mm. After a drawing tool finishes a shape, `tool` goes back to select.
   */
  let {
    tool = $bindable("select"),
    cursor = $bindable(null),
  }: { tool?: ToolId; cursor?: Point | null } = $props();

  const drawing = $derived.by((): ToolpathDrawing | null => {
    if (workspace.showsJob) {
      // The job's own toolpath, apart from the design preview's playback.
      return machineJob.run ? jobDrawing(machineJob.run, editor.doc.layers) : null;
    }
    const { timeline, progress } = preview;
    if (!workspace.showsToolpath || !timeline || !progress) return null;
    return { timeline, colors: layerColors(timeline, editor.doc.layers), progress };
  });
  /** Over the read-only design while a file or a frame runs. */
  const jobLabel = $derived(
    workspace.showsJob ? jobViewLabel(machineJob.progress, machineJob.run !== null) : null,
  );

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
    {#if jobLabel}
      <p
        role="status"
        class="pointer-events-none absolute top-7 left-1/2 max-w-[calc(100%-1rem)] -translate-x-1/2 truncate rounded-md border bg-background/90 px-3 py-1 text-xs shadow-sm"
      >
        {jobLabel}
      </p>
    {/if}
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
  {#if workspace.showsJob}<JobCard />{/if}
</section>
