<script lang="ts">
  import { onMount, untrack } from "svelte";
  import * as Resizable from "#lib/components/ui/resizable/index.js";
  import * as Tooltip from "#lib/components/ui/tooltip/index.js";
  import Actions from "#lib/actions/Actions.svelte";
  import FileImport from "#lib/import/FileImport.svelte";
  import ArtLibraryDialog from "#lib/art/ArtLibraryDialog.svelte";
  import { artDialog } from "#lib/art/dialog.svelte.js";
  import { artLibrary } from "#lib/art/library.svelte.js";
  import JobSetupDialog from "#lib/gcode/JobSetupDialog.svelte";
  import RunFileChecklist from "#lib/machine/RunFileChecklist.svelte";
  import TestGridDialog from "#lib/test-grid/TestGridDialog.svelte";
  import ProjectFiles from "#lib/project/ProjectFiles.svelte";
  import { project } from "#lib/project/project.svelte.js";
  import { actions } from "#lib/actions/registry.svelte.js";
  import { arrangeActions } from "#lib/document/arrange-actions.js";
  import { editActions } from "#lib/document/edit-actions.js";
  import { editor } from "#lib/document/editor.svelte.js";
  import { selection } from "#lib/document/selection.svelte.js";
  import CanvasArea from "#lib/shell/CanvasArea.svelte";
  import Inspector from "#lib/shell/Inspector.svelte";
  import StatusBar from "#lib/shell/StatusBar.svelte";
  import ToolRail from "#lib/shell/ToolRail.svelte";
  import TopBar from "#lib/shell/TopBar.svelte";
  import { panelLayout } from "#lib/shell/panel-layout.js";
  import type { ToolId } from "#lib/shell/tools.js";
  import ConnectionPanel from "#lib/machine/ConnectionPanel.svelte";
  import { machine as connection } from "#lib/machine/connection.svelte.js";
  import { machineControl } from "#lib/machine/control.svelte.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import MachineConsole from "#lib/machine/MachineConsole.svelte";
  import { startConsole } from "#lib/machine/console-actions.js";
  import { machineConsole } from "#lib/machine/console.svelte.js";
  import JobPanel from "#lib/machine/JobPanel.svelte";
  import JogPad from "#lib/machine/JogPad.svelte";
  import SetupChecklist from "#lib/machine/SetupChecklist.svelte";
  import { machineSetup } from "#lib/machine/setup.svelte.js";
  import { startJob } from "#lib/machine/job-actions.js";
  import { machineJob } from "#lib/machine/job.svelte.js";
  import { toolpathPreview } from "#lib/toolpath/preview.svelte.js";
  // PROTOTYPE (#67): workspace modes.
  import ModeBar from "#lib/prototype/ModeBar.svelte";
  import PreviewPanel from "#lib/prototype/PreviewPanel.svelte";
  import JobCard from "#lib/prototype/JobCard.svelte";
  import { fakeJob, MODES, workspace } from "#lib/prototype/modes.svelte.js";

  // Canvas | inspector, as percentages of the window width.
  const layout = panelLayout("main", [76, 24]);
  let tool = $state<ToolId>("select");
  let inspectorTab = $state("properties");
  let cursor = $state<{ x: number; y: number } | null>(null);
  // Where the pointer last was over the canvas: "Paste" from the palette lands there.
  let lastCursor: { x: number; y: number } | null = null;
  $effect(() => {
    if (cursor) lastCursor = cursor;
  });

  // App-wide: the status bar follows the connection even when the Machine tab is closed.
  onMount(() => {
    const started = connection.start();
    // The machine profile too: it sets the bed size the editor uses.
    const profile = machineSettings.start(() => machineControl.canConfigure);
    return () => {
      void started.then((stop) => stop());
      void profile.then((stop) => stop());
    };
  });
  onMount(() => startConsole(machineConsole, () => connection.connected));
  // A running job holds the app busy, so it is followed app-wide too.
  onMount(() => startJob(machineJob, () => connection.connected));
  onMount(() =>
    actions.register(
      ...editActions(editor, selection, { pasteTarget: () => lastCursor }),
      // The active machine profile's bed, as the canvas draws it.
      ...arrangeActions(editor, selection, () => machineSettings.bed),
      {
        id: "art.show",
        title: "Show the art library",
        group: "Art",
        keywords: ["clip art", "shapes", "icons", "arrows", "frames", "library", "symbols"],
        run: () => (inspectorTab = "art"),
      },
      {
        id: "art.add",
        title: "Add art to the art library…",
        group: "Art",
        keywords: ["clip art", "import", "svg", "dxf", "folder", "library"],
        enabled: () => artLibrary.available,
        hint: "The art library needs the desktop app",
        run: () => {
          inspectorTab = "art";
          artDialog.open("add");
        },
      },
      {
        id: "art.import-lightburn",
        title: "Import LightBurn art library…",
        group: "Art",
        keywords: ["lbart", "lightburn", "clip art", "library", "import"],
        enabled: () => artLibrary.available,
        hint: "The art library needs the desktop app",
        run: () => {
          inspectorTab = "art";
          void artLibrary.importLightBurn();
        },
      },
      {
        id: "art.save-selection",
        title: "Save selection to art library…",
        group: "Art",
        keywords: ["clip art", "logo", "keep", "reuse", "library"],
        enabled: () => artLibrary.available && artLibrary.canSaveSelection,
        hint: artLibrary.available
          ? "Select something first"
          : "The art library needs the desktop app",
        run: () => {
          inspectorTab = "art";
          artDialog.open("save");
        },
      },
      {
        id: "machine.setup",
        title: "Set up this machine…",
        group: "Machine",
        keywords: ["setup", "wizard", "checklist", "first run", "calibrate", "profile"],
        enabled: () => machineSetup.available,
        hint: "Connect to a machine first",
        run: () => {
          workspace.go("machine");
          void machineSetup.reopen();
        },
      },
    ),
  );
  // Offers the setup checklist the first time a machine without a profile connects.
  $effect(() => {
    const state = connection.state;
    const port = state.status === "connected" ? state.port.key : null;
    const profile = machineSettings.profile;
    untrack(() => machineSetup.follow(port, profile));
  });

  // Connecting reads the settings, once the machine is idle: GRBL leaves `$$`
  // unparsed in a hold.
  $effect(() => {
    if (machineSettings.pending && machineControl.canConfigure) {
      untrack(() => void machineSettings.readPending());
    }
  });

  // A running design follows the head's reported position...
  $effect(() => {
    const status = connection.status;
    untrack(() => machineJob.follow(status));
  });
  // PROTOTYPE (#67): the canvas shows the design in Prepare, the planned
  // toolpath in Preview, and the running (simulated) job in Machine.
  $effect(() => {
    const mode = workspace.mode;
    const toolpath = fakeJob.toolpath;
    const completed = fakeJob.completed;
    untrack(() => {
      if (mode === "machine" && toolpath) {
        toolpathPreview.follow(toolpath, { completed });
      } else {
        toolpathPreview.unfollow();
        toolpathPreview.toggle(mode !== "prepare");
      }
    });
  });
  onMount(() =>
    actions.register(
      ...MODES.map((mode) => ({
        id: `mode.${mode.id}`,
        title: `Go to ${mode.label}`,
        group: "View",
        keywords: ["mode", "workspace", mode.id],
        shortcut: `Mod+${mode.key}`,
        run: () => workspace.go(mode.id),
      })),
      {
        id: "mode.preview-play",
        title: "Play or pause the toolpath",
        group: "View",
        keywords: ["preview", "playback"],
        shortcut: " ",
        enabled: () => workspace.mode === "preview",
        run: () => toolpathPreview.playPause(),
      },
    ),
  );
</script>

<Tooltip.Provider delayDuration={400}>
  <div
    data-testid="editor-shell"
    class="flex h-dvh flex-col overflow-hidden bg-background text-foreground"
  >
    <TopBar project={project.name} />
    <ModeBar project={project.name} />
    <div class="flex min-h-0 flex-1">
      {#if workspace.mode === "prepare"}<ToolRail bind:tool />{/if}
      <Resizable.PaneGroup direction="horizontal" onLayoutChange={layout.save}>
        <Resizable.Pane defaultSize={layout.sizes[0]} minSize={40}>
          <div class="flex h-full flex-col">
            <div class="min-h-0 flex-1">
              <CanvasArea bind:tool bind:cursor readonly={workspace.mode !== "prepare"} />
            </div>
            {#if workspace.mode === "machine"}<JobCard />{/if}
          </div>
        </Resizable.Pane>
        <Resizable.Handle />
        <Resizable.Pane defaultSize={layout.sizes[1]} minSize={16} maxSize={45}>
          {#if workspace.mode === "prepare"}
            <Inspector bind:tab={inspectorTab} />
          {:else if workspace.mode === "preview"}
            <PreviewPanel project={project.name} />
          {:else}
            <aside aria-label="Machine" class="h-full space-y-4 overflow-auto bg-background p-3">
              <ConnectionPanel />
              <SetupChecklist />
              <JobPanel />
              <JogPad />
              <MachineConsole />
            </aside>
          {/if}
        </Resizable.Pane>
      </Resizable.PaneGroup>
    </div>
    <StatusBar
      connection={connection.statusText}
      status={connection.status}
      job={machineJob.progress}
      {cursor}
    />
  </div>
  <Actions />
  <FileImport />
  <ArtLibraryDialog />
  <ProjectFiles />
  <JobSetupDialog />
  <RunFileChecklist />
  <TestGridDialog />
</Tooltip.Provider>
