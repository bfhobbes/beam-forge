import { describe, expect, it, vi } from "vite-plus/test";
import { ActionRegistry } from "#lib/actions/registry.svelte.js";
import { MemoryClipboard } from "#lib/desktop/clipboard.svelte.js";
import { Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { insert } from "#lib/document/commands.js";
import { editActions } from "#lib/document/edit-actions.js";
import { DocumentEditor } from "#lib/document/editor.svelte.js";
import { Selection } from "#lib/document/selection.svelte.js";
import { IDENTITY } from "#lib/document/transform.js";
import { actionButton, fileMenu, documentTitle, recentMenu, shortcutText } from "./title-bar.js";

const registry = (mac = false) => new ActionRegistry({ mac, storage: null });

function fileActions(actions: ActionRegistry, available = true) {
  const ran: string[] = [];
  const action = (id: string, title: string, desktopOnly = false) => ({
    id,
    title,
    group: "File",
    enabled: desktopOnly ? () => available : undefined,
    hint: desktopOnly ? "Projects need the desktop app" : undefined,
    run: () => void ran.push(id),
  });
  actions.register(
    action("file.new", "New project"),
    action("file.open", "Open project…", true),
    action("file.save", "Save project", true),
    action("file.save-as", "Save project as…", true),
    action("file.import", "Import SVG or DXF…"),
  );
  return ran;
}

describe("File menu", () => {
  it("lists New, Open, Save, Save As and Import with their shortcuts", () => {
    const actions = registry();
    fileActions(actions);
    const menu = fileMenu(actions);
    expect(menu.map((entry) => entry.label)).toEqual([
      "New",
      "Open…",
      "Save",
      "Save As…",
      "Import…",
    ]);
    expect(menu.map((entry) => shortcutText(entry.shortcut!, false))).toEqual([
      "Ctrl+N",
      "Ctrl+O",
      "Ctrl+S",
      "Ctrl+Shift+S",
      "Ctrl+I",
    ]);
  });

  it("runs each entry's action", () => {
    const actions = registry();
    const ran = fileActions(actions);
    for (const entry of fileMenu(actions)) entry.run();
    expect(ran).toEqual(["file.new", "file.open", "file.save", "file.save-as", "file.import"]);
  });

  it("disables entries their action disables, with the reason", () => {
    const actions = registry();
    const ran = fileActions(actions, false);
    const save = fileMenu(actions).find((entry) => entry.id === "file.save")!;
    expect(save.enabled).toBe(false);
    expect(save.detail).toBe("Projects need the desktop app");
    save.run();
    expect(ran).toEqual([]);
  });

  it("leaves out actions that aren't registered", () => {
    const actions = registry();
    actions.register({ id: "file.new", title: "New project", group: "File", run() {} });
    expect(fileMenu(actions).map((entry) => entry.id)).toEqual(["file.new"]);
  });

  it("lists recent projects by name, opening each by its path", () => {
    const actions = registry();
    const open = vi.fn<(path: string) => void>();
    const recent = [
      { name: "Coaster", path: "C:/work/coaster.bfp" },
      { name: "Lid", path: "C:/work/lid.bfp" },
    ];
    actions.register(
      ...recent.map(({ name, path }) => ({
        id: `file.open-recent:${path}`,
        title: `Open recent: ${name}`,
        group: "File",
        run: () => open(path),
      })),
    );
    const menu = recentMenu(actions, recent);
    expect(menu.map((entry) => [entry.label, entry.detail])).toEqual([
      ["Coaster", "C:/work/coaster.bfp"],
      ["Lid", "C:/work/lid.bfp"],
    ]);
    menu[1].run();
    expect(open).toHaveBeenCalledWith("C:/work/lid.bfp");
    expect(recentMenu(actions, [])).toEqual([]);
  });
});

describe("Undo and Redo buttons", () => {
  it("enable and disable with the history, the tooltip naming the shortcut", () => {
    const editor = new DocumentEditor(new Lifecycle());
    const actions = registry();
    actions.register(
      ...editActions(editor, new Selection(editor), {
        clipboard: new MemoryClipboard(),
        pasteTarget: () => null,
      }),
    );
    const undo = () => actionButton(actions, "edit.undo", "Undo");
    const redo = () => actionButton(actions, "edit.redo", "Redo");

    expect(undo()).toMatchObject({ enabled: false, tooltip: "Nothing to undo" });
    expect(redo()).toMatchObject({ enabled: false, tooltip: "Nothing to redo" });

    editor.execute(
      insert([
        {
          type: "rect",
          id: "a",
          name: "a",
          layerId: "layer-1",
          transform: IDENTITY,
          width: 10,
          height: 5,
          cornerRadius: 0,
        },
      ]),
    );
    expect(undo()).toMatchObject({ enabled: true, tooltip: "Undo (Ctrl+Z)" });
    expect(redo().enabled).toBe(false);

    undo().run();
    expect(editor.doc.objects).toEqual([]);
    expect(undo().enabled).toBe(false);
    expect(redo()).toMatchObject({ enabled: true, tooltip: "Redo (Ctrl+Shift+Z)" });
  });

  it("shows macOS shortcuts as symbols", () => {
    const actions = registry(true);
    actions.register({ id: "file.save", title: "Save project", group: "File", run() {} });
    expect(actionButton(actions, "file.save", "Save").tooltip).toBe("Save project (⌘S)");
  });

  it("is disabled while its action isn't registered", () => {
    expect(actionButton(registry(), "edit.undo", "Undo")).toMatchObject({
      enabled: false,
      tooltip: "Undo",
    });
  });
});

describe("document title", () => {
  it("shows the name, the unsaved state and the path", () => {
    expect(documentTitle({ name: "Coaster", path: "C:/work/coaster.bfp" }, true)).toEqual({
      name: "Coaster",
      dirty: true,
      tooltip: "C:/work/coaster.bfp",
    });
    expect(documentTitle({ name: "Untitled", path: null }, false)).toEqual({
      name: "Untitled",
      dirty: false,
      tooltip: "Not saved yet",
    });
  });
});
