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
  import MachinePanel from "#lib/shell/MachinePanel.svelte";
  import ModeBar from "#lib/shell/ModeBar.svelte";
  import PreviewPanel from "#lib/shell/PreviewPanel.svelte";
  import StatusBar from "#lib/shell/StatusBar.svelte";
  import ToolRail from "#lib/shell/ToolRail.svelte";
  import TopBar from "#lib/shell/TopBar.svelte";
  import { panelLayout } from "#lib/shell/panel-layout.js";
  import { shellActions, type InspectorTab } from "#lib/shell/shell-actions.js";
  import { toolActions, type ToolId } from "#lib/shell/tools.js";
  import { workspace } from "#lib/shell/workspace.svelte.js";
  import { machine as connection } from "#lib/machine/connection.svelte.js";
  import { machineControl } from "#lib/machine/control.svelte.js";
  import { machineSettings } from "#lib/machine/settings.svelte.js";
  import { startConsole } from "#lib/machine/console-actions.js";
  import { machineConsole } from "#lib/machine/console.svelte.js";
  import { machineSetup } from "#lib/machine/setup.svelte.js";
  import { startJob } from "#lib/machine/job-actions.js";
  import { machineJob } from "#lib/machine/job.svelte.js";
  import { keepAwake } from "#lib/machine/keep-awake.svelte.js";
  import { testGrid } from "#lib/test-grid/generator.svelte.js";
  import { textEditing } from "#lib/text/text-editing.svelte.js";

  // Canvas | inspector, as percentages of the window width.
  const layout = panelLayout("main", [76, 24]);
  let tool = $state<ToolId>("select");
  let inspectorTab = $state<InspectorTab>("properties");
  let cursor = $state<{ x: number; y: number } | null>(null);
  // Where the pointer last was over the canvas: "Paste" from the palette lands there.
  let lastCursor: { x: number; y: number } | null = null;
  $effect(() => {
    if (cursor) lastCursor = cursor;
  });

  // App-wide: the status bar follows the connection in every workspace mode.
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
  // Starting a design run or a file run shows it in Machine; nothing switches back.
  onMount(() => workspace.followJobStarts(machineJob));
  // Sent at startup so the backend holds the lock (or not) for any job.
  onMount(() => {
    const started = keepAwake.start();
    return () => void started.then((stop) => stop());
  });
  onMount(() =>
    actions.register(
      ...workspace.actions(),
      // Editing the design and picking a tool work in Prepare only.
      ...workspace.prepareOnly([
        ...editActions(editor, selection, { pasteTarget: () => lastCursor }),
        // The active machine profile's bed, as the canvas draws it.
        ...arrangeActions(editor, selection, () => machineSettings.bed),
        ...toolActions((next) => (tool = next)),
      ]),
      ...shellActions({
        workspace,
        showTab: (tab) => (inspectorTab = tab),
        art: {
          get available() {
            return artLibrary.available;
          },
          get canSaveSelection() {
            return artLibrary.canSaveSelection;
          },
          openDialog: (mode) => artDialog.open(mode),
          importLightBurn: () => void artLibrary.importLightBurn(),
        },
        setup: {
          get available() {
            return machineSetup.available;
          },
          reopen: () => void machineSetup.reopen(),
        },
        testGrid: {
          get available() {
            return testGrid.available;
          },
          open: () => void testGrid.open(textEditing.defaults.fontFamily),
        },
      }),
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

  // A running design follows the head's reported position; Machine's canvas
  // draws it from `machineJob.run`, apart from the design preview.
  $effect(() => {
    const status = connection.status;
    untrack(() => machineJob.follow(status));
  });
</script>

<Tooltip.Provider delayDuration={400}>
  <div
    data-testid="editor-shell"
    class="flex h-dvh flex-col overflow-hidden bg-background text-foreground"
  >
    <TopBar name={project.name} path={project.path} recent={project.recent} />
    <ModeBar />
    <div class="flex min-h-0 flex-1">
      {#if workspace.editing}<ToolRail bind:tool />{/if}
      <Resizable.PaneGroup direction="horizontal" onLayoutChange={layout.save}>
        <Resizable.Pane defaultSize={layout.sizes[0]} minSize={40}>
          <CanvasArea bind:tool bind:cursor />
        </Resizable.Pane>
        <Resizable.Handle />
        <Resizable.Pane defaultSize={layout.sizes[1]} minSize={16} maxSize={45}>
          {#if workspace.mode === "prepare"}
            <Inspector bind:tab={inspectorTab} />
          {:else if workspace.mode === "preview"}
            <PreviewPanel />
          {:else}
            <MachinePanel />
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
