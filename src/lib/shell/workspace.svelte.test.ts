import { describe, expect, it, vi } from "vite-plus/test";
import { ActionRegistry } from "#lib/actions/registry.svelte.js";
import { MemoryClipboard } from "#lib/desktop/clipboard.svelte.js";
import { Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { arrangeActions } from "#lib/document/arrange-actions.js";
import { insert } from "#lib/document/commands.js";
import { editActions } from "#lib/document/edit-actions.js";
import { DocumentEditor } from "#lib/document/editor.svelte.js";
import type { SceneObject } from "#lib/document/model.js";
import { Selection } from "#lib/document/selection.svelte.js";
import { IDENTITY } from "#lib/document/transform.js";
import { DEFAULT_PLACEMENT } from "#lib/gcode/job-setup.svelte.js";
import { atFeedRate } from "#lib/toolpath/fixtures.js";
import { ToolpathPreview } from "#lib/toolpath/preview.svelte.js";
import { toolpathActions } from "#lib/toolpath/toolpath-actions.js";
import { emptyDocument } from "#lib/document/model.js";
import { shellActions, type InspectorTab } from "./shell-actions.js";
import { toolActions } from "./tools.js";
import { EDIT_IN_PREPARE, Workspace } from "./workspace.svelte.js";

const rect = (id: string): SceneObject => ({
  type: "rect",
  id,
  name: id,
  layerId: "layer-1",
  transform: IDENTITY,
  width: 10,
  height: 5,
  cornerRadius: 0,
});

const press = (key: string, extra: { ctrlKey?: boolean; shiftKey?: boolean } = {}) => ({
  key,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  target: null,
  ...extra,
});

/** A window's worth of actions over a design with one selected rectangle. */
function setup({ testGridAvailable = true } = {}) {
  const workspace = new Workspace();
  const editor = new DocumentEditor(new Lifecycle());
  editor.execute(insert([rect("a"), rect("b")]));
  const selection = new Selection(editor);
  selection.set(["a", "b"]);
  const preview = new ToolpathPreview({
    adapter: {
      available: true,
      toolpath: async () =>
        atFeedRate(
          {
            start: { x: 0, y: 0 },
            layers: [
              {
                layerId: "layer-1",
                airAssist: false,
                moves: [{ kind: "cut", to: { x: 10, y: 0 }, power: 50, speed: 600 }],
              },
            ],
          },
          6000,
        ),
    },
    request: () => ({ document: emptyDocument(), profile: null, placement: DEFAULT_PLACEMENT }),
  });
  let tab: InspectorTab = "properties";
  const reopen = vi.fn();
  const openDialog = vi.fn();
  const openTestGrid = vi.fn();
  let tool = "select";
  const registry = new ActionRegistry({ mac: false, storage: null });
  registry.register(
    ...workspace.actions(),
    ...workspace.prepareOnly([
      ...editActions(editor, selection, { clipboard: new MemoryClipboard() }),
      ...arrangeActions(editor, selection, () => ({ width: 400, height: 400 })),
      ...toolActions((next) => (tool = next)),
    ]),
    ...shellActions({
      workspace,
      showTab: (next) => (tab = next),
      art: { available: true, canSaveSelection: true, openDialog, importLightBurn: () => {} },
      setup: { available: true, reopen },
      testGrid: { available: testGridAvailable, open: openTestGrid },
    }),
    ...toolpathActions(preview, workspace),
  );
  const enabled = (id: string) => {
    const action = registry.get(id);
    if (!action) throw new Error(`no action ${id}`);
    return registry.enabled(action);
  };
  return {
    workspace,
    editor,
    selection,
    preview,
    registry,
    enabled,
    reopen,
    openTestGrid,
    tab: () => tab,
    tool: () => tool,
  };
}

describe("workspace modes", () => {
  it("starts in Prepare, editing", () => {
    const { workspace } = setup();
    expect(workspace.mode).toBe("prepare");
    expect(workspace.editing).toBe(true);
    expect(workspace.showsToolpath).toBe(false);
  });

  it("switches modes from the palette actions", () => {
    const { workspace, registry } = setup();
    expect(registry.get("mode.preview")?.title).toBe("Go to Preview");
    registry.run("mode.preview");
    expect(workspace.mode).toBe("preview");
    registry.run("mode.machine");
    expect(workspace.mode).toBe("machine");
    registry.run("mode.prepare");
    expect(workspace.mode).toBe("prepare");
  });

  it("switches modes with Mod+1, Mod+2 and Mod+3", () => {
    const { workspace, registry } = setup();
    expect(registry.handleKey(press("2", { ctrlKey: true }))).toBe(true);
    expect(workspace.mode).toBe("preview");
    expect(registry.handleKey(press("3", { ctrlKey: true }))).toBe(true);
    expect(workspace.mode).toBe("machine");
    expect(registry.handleKey(press("1", { ctrlKey: true }))).toBe(true);
    expect(workspace.mode).toBe("prepare");
  });

  it("replaces the toolpath toggle with Go to Preview", () => {
    const { registry } = setup();
    expect(registry.get("view.toolpath")).toBeUndefined();
    const found = registry.search("toolpath").map((action) => action.id);
    expect(found).toContain("mode.preview");
  });

  it("disables editing, tools and arranging outside Prepare, but not undo and redo", () => {
    const { workspace, registry, enabled } = setup();
    const editing = [
      "edit.delete",
      "edit.cut",
      "edit.copy",
      "edit.duplicate",
      "edit.select-all",
      "edit.deselect",
      "edit.nudge-left",
      "edit.group",
      "arrange.mirror-horizontal",
      "arrange.align-left",
      "tool.rectangle",
      "tool.select",
      "art.save-selection",
    ];
    for (const id of editing) expect(enabled(id), id).toBe(true);
    expect(enabled("edit.undo")).toBe(true);

    for (const mode of ["preview", "machine"] as const) {
      workspace.show(mode);
      for (const id of editing) {
        expect(enabled(id), `${id} in ${mode}`).toBe(false);
        expect(registry.hint(registry.get(id)!), id).toBe(EDIT_IN_PREPARE);
      }
      expect(enabled("edit.undo")).toBe(true);
    }
    workspace.show("preview");
    registry.run("edit.undo");
    expect(enabled("edit.redo")).toBe(true);
  });

  it("keeps an action's own hint in Prepare", () => {
    const { registry, selection } = setup();
    selection.set([]);
    expect(registry.hint(registry.get("edit.delete")!)).toBe("Select something first");
  });

  it("Delete and the arrow keys do nothing to the design outside Prepare", () => {
    const { workspace, registry, editor, selection } = setup();
    workspace.show("preview");
    expect(registry.handleKey(press("Delete"))).toBe(false);
    expect(registry.handleKey(press("ArrowLeft"))).toBe(false);
    expect(editor.doc.objects).toHaveLength(2);
    // The selection is kept for when Prepare comes back.
    expect(selection.ids).toEqual(["a", "b"]);
    workspace.show("prepare");
    expect(registry.handleKey(press("Delete"))).toBe(true);
    expect(editor.doc.objects).toHaveLength(0);
  });

  it("machine.setup opens Machine", () => {
    const { workspace, registry, reopen } = setup();
    registry.run("machine.setup");
    expect(workspace.mode).toBe("machine");
    expect(reopen).toHaveBeenCalledOnce();
  });

  it("art.show and art.add open the Art tab in Prepare", () => {
    const { workspace, registry, tab } = setup();
    workspace.show("machine");
    registry.run("art.show");
    expect(workspace.mode).toBe("prepare");
    expect(tab()).toBe("art");
    workspace.show("preview");
    registry.run("art.add");
    expect(workspace.mode).toBe("prepare");
  });

  it("test-grid.open opens the material test grid from Prepare", () => {
    const { workspace, registry, enabled, openTestGrid } = setup();
    const action = registry.get("test-grid.open");
    expect(action?.title).toBe("Material test grid…");
    expect(action?.group).toBe("Art");
    workspace.show("machine");
    expect(enabled("test-grid.open")).toBe(true);
    registry.run("test-grid.open");
    expect(workspace.mode).toBe("prepare");
    expect(openTestGrid).toHaveBeenCalledOnce();
  });

  it("test-grid.open is disabled without the test grid (browser preview)", () => {
    const { registry, enabled } = setup({ testGridAvailable: false });
    expect(enabled("test-grid.open")).toBe(false);
    expect(registry.hint(registry.get("test-grid.open")!)).toBe(
      "The material test grid needs the desktop app",
    );
  });

  it("plans the toolpath only in Preview", () => {
    const { workspace } = setup();
    expect(workspace.plansToolpath).toBe(false);
    workspace.show("preview");
    expect(workspace.plansToolpath).toBe(true);
    workspace.show("machine");
    expect(workspace.plansToolpath).toBe(false);
  });

  it("shows the design's toolpath in Preview and the job in Machine", () => {
    const { workspace } = setup();
    workspace.show("preview");
    expect(workspace.showsToolpath).toBe(true);
    expect(workspace.showsJob).toBe(false);
    workspace.show("machine");
    expect(workspace.showsToolpath).toBe(false);
    expect(workspace.showsJob).toBe(true);
    workspace.show("prepare");
    expect(workspace.showsToolpath).toBe(false);
    expect(workspace.showsJob).toBe(false);
  });

  it("plays the toolpath only in Preview with a plan", async () => {
    const { workspace, preview, enabled, registry } = setup();
    workspace.show("preview");
    expect(enabled("view.toolpath-play")).toBe(false);
    await preview.refresh();
    expect(enabled("view.toolpath-play")).toBe(true);
    registry.run("view.toolpath-play");
    expect(preview.playing).toBe(true);
    for (const mode of ["prepare", "machine"] as const) {
      workspace.show(mode);
      expect(enabled("view.toolpath-play"), mode).toBe(false);
    }
  });
});
