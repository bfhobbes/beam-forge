import { describe, expect, it, vi } from "vite-plus/test";
import type { ArtItem } from "#lib/bindings/art/ArtItem.js";
import type { ArtLibraryInfo } from "#lib/bindings/art/ArtLibraryInfo.js";
import type { ImportedPath } from "#lib/bindings/ImportedPath.js";
import { selectionBounds } from "#lib/canvas/arrange.js";
import { Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { DrawingLayer } from "#lib/document/drawing-layer.svelte.js";
import { DocumentEditor } from "#lib/document/editor.svelte.js";
import { Selection } from "#lib/document/selection.svelte.js";
import { previewArt, PREVIEW_NO_ART, type ArtAdapter } from "./adapter.js";
import { ArtLibraryStore } from "./library.svelte.js";

function square(size: number): ImportedPath {
  return {
    name: "",
    color: "#000000",
    subpaths: [
      {
        start: { x: 0, y: 0 },
        segments: [
          { kind: "line", to: { x: size, y: 0 } },
          { kind: "line", to: { x: size, y: size } },
          { kind: "line", to: { x: 0, y: size } },
        ],
        closed: true,
      },
    ],
  };
}

const builtIn: ArtItem[] = [
  { id: "square", name: "Square", category: "Shapes", paths: [square(20)] },
  { id: "star", name: "Star", category: "Shapes", paths: [square(10)] },
  { id: "arrow-right", name: "Arrow right", category: "Arrows", paths: [square(5)] },
];

/** Libraries in memory, changed as the Rust store does. */
function fakeAdapter() {
  const users = new Map<string, { name: string; items: ArtItem[] }>();
  const info = (id: string): ArtLibraryInfo => {
    const builtInLibrary = id === "built-in";
    const items = builtInLibrary ? builtIn : users.get(id)!.items;
    return {
      id,
      name: builtInLibrary ? "Built-in" : users.get(id)!.name,
      builtIn: builtInLibrary,
      items: items.map(({ id, name, category }) => ({ id, name, category })),
    };
  };
  const catalog = () => ({
    libraries: [info("built-in"), ...[...users.keys()].map(info)],
    problems: [],
  });
  let next = 0;
  const open = (target: Parameters<ArtAdapter["add"]>[0]) => {
    if (target.kind === "existing") return target.id;
    const id = `art-${++next}`;
    users.set(id, { name: target.name, items: [] });
    return id;
  };
  const item = vi.fn(async (library: string, id: string) => {
    const items = library === "built-in" ? builtIn : (users.get(library)?.items ?? []);
    const found = items.find((candidate) => candidate.id === id);
    if (!found) throw new Error("That art item no longer exists.");
    return found;
  });
  const adapter: ArtAdapter = {
    available: true,
    catalog: async () => catalog(),
    item,
    add: async (target) => {
      const id = open(target);
      users
        .get(id)!
        .items.push({ id: `item-${++next}`, name: "badge", category: "Logos", paths: [square(3)] });
      return {
        library: info(id),
        added: 1,
        replaced: 0,
        notes: ["line.dxf: no units given, read in millimetres."],
      };
    },
    importLightBurn: async () => {
      const id = "lightburn-stars";
      const replaced = users.get(id)?.items.length ?? 0;
      const version = replaced ? 2 : 1;
      users.set(id, {
        name: "Stars",
        items: [
          { id: "lightburn-0", name: `Star v${version}`, category: "", paths: [square(version)] },
        ],
      });
      return {
        libraries: [
          {
            library: info(id),
            added: 1,
            replaced,
            notes: ["Left out 1 item with only images: Photo."],
          },
        ],
        failed: ["BMP.lbart: Nothing in it can be cut as vectors."],
      };
    },
    save: async (target, name, category, paths) => {
      const id = open(target);
      const item = { id: `item-${++next}`, name, category, paths };
      users.get(id)!.items.push(item);
      return { item: { id: item.id, name, category }, library: info(id) };
    },
    deleteItem: async (library, id) => {
      const user = users.get(library)!;
      user.items = user.items.filter((item) => item.id !== id);
      return catalog();
    },
    deleteLibrary: async (id) => {
      users.delete(id);
      return catalog();
    },
  };
  return { adapter, item };
}

function setup(adapter: ArtAdapter = fakeAdapter().adapter) {
  const editor = new DocumentEditor(new Lifecycle());
  const selection = new Selection(editor);
  const layer = new DrawingLayer();
  const store = new ArtLibraryStore(adapter, editor, selection, (doc) => layer.forNewShape(doc));
  return { store, editor, selection };
}

describe("the art library", () => {
  it("lists the built-in art by library and category, filtered by name", async () => {
    const { store } = setup();
    await store.load();
    const shape = (s: typeof store.sections) =>
      s.map((section) => [
        section.library.name,
        section.categories.map((category) => [category.name, category.items.map((i) => i.name)]),
      ]);
    expect(shape(store.sections)).toEqual([
      [
        "Built-in",
        [
          ["Shapes", ["Square", "Star"]],
          ["Arrows", ["Arrow right"]],
        ],
      ],
    ]);
    store.query = "sq";
    expect(shape(store.sections)).toEqual([["Built-in", [["Shapes", ["Square"]]]]]);
    store.query = "zzz";
    expect(store.sections).toEqual([]);
  });

  it("places an item centred on a point, as one undo step, selected", async () => {
    const { store, editor, selection } = setup();
    expect(await store.place("built-in", "square", { x: 100, y: 100 })).toBe(true);
    const [placed] = editor.doc.objects;
    expect(selection.ids).toEqual([placed.id]);
    expect(selectionBounds(editor.doc, [placed.id])).toEqual({
      minX: 90,
      minY: 90,
      maxX: 110,
      maxY: 110,
    });
    editor.undo();
    expect(editor.doc.objects).toEqual([]);
    expect(editor.doc.layers).toEqual([]);
  });

  it("fetches each item once for thumbnails and placing", async () => {
    const fake = fakeAdapter();
    const { store } = setup(fake.adapter);
    await Promise.all([store.item("built-in", "star"), store.item("built-in", "star")]);
    await store.place("built-in", "star", { x: 0, y: 0 });
    expect(fake.item).toHaveBeenCalledTimes(1);
    expect(store.loadedItem("built-in", "star")).toMatchObject({ item: { name: "Star" } });
    await store.item("built-in", "gone").catch(() => {});
    expect(store.loadedItem("built-in", "gone")).toEqual({
      error: "That art item no longer exists.",
    });
  });

  it("adds files and saves the selection into user libraries", async () => {
    const { store, editor, selection } = setup();
    await store.load();
    const shop = await store.add({ kind: "new", name: "Shop" }, false);
    expect(shop).toBe("art-1");
    expect(store.notice?.text).toBe(
      "Added 1 item to “Shop”. line.dxf: no units given, read in millimetres.",
    );
    expect(store.userLibraries.map((library) => library.name)).toEqual(["Shop"]);

    expect(store.canSaveSelection).toBe(false);
    expect(await store.saveSelection({ kind: "existing", id: shop! }, "Mine", "")).toBeNull();
    await store.place("built-in", "square", { x: 0, y: 0 });
    expect(selection.ids).toHaveLength(1);
    expect(await store.saveSelection({ kind: "existing", id: shop! }, "Copy", "Mine")).toBe(shop);
    expect(store.notice?.text).toBe("Saved “Copy” to “Shop”.");
    const items = store.userLibraries[0].items;
    expect(items.map((item) => [item.name, item.category])).toEqual([
      ["badge", "Logos"],
      ["Copy", "Mine"],
    ]);
    const saved = await store.item(shop!, items[1].id);
    expect(saved.paths).toHaveLength(1);
    expect(editor.doc.objects).toHaveLength(1);
  });

  it("imports LightBurn libraries, forgetting replaced items' old geometry", async () => {
    const { store } = setup();
    expect(await store.importLightBurn()).toBe(true);
    expect(store.notice).toEqual({
      kind: "done",
      text:
        "Imported 1 item into “Stars”. Left out 1 item with only images: Photo. " +
        "Couldn’t import BMP.lbart: Nothing in it can be cut as vectors.",
    });
    const first = await store.item("lightburn-stars", "lightburn-0");
    expect(first.name).toBe("Star v1");
    // No categories: one group without a heading.
    const stars = store.sections.find((section) => section.library.id === "lightburn-stars")!;
    expect(stars.categories.map((category) => category.name)).toEqual([""]);

    await store.importLightBurn();
    expect(store.notice?.text).toContain("Imported 1 item into “Stars”, replacing 1 from before.");
    expect((await store.item("lightburn-stars", "lightburn-0")).name).toBe("Star v2");
    expect(store.userLibraries).toHaveLength(1);
  });

  it("names uncategorised items Other when a library also has categories", async () => {
    const { store } = setup();
    const id = (await store.add({ kind: "new", name: "Shop" }, false))!;
    await store.place("built-in", "square", { x: 0, y: 0 });
    await store.saveSelection({ kind: "existing", id }, "Loose", "");
    const shop = store.sections.find((section) => section.library.id === id)!;
    expect(shop.categories.map((category) => category.name)).toEqual(["Logos", "Other"]);
  });

  it("deletes user items and libraries", async () => {
    const { store } = setup();
    const id = (await store.add({ kind: "new", name: "Shop" }, false))!;
    const [item] = store.userLibraries[0].items;
    expect(await store.deleteItem(id, item.id)).toBe(true);
    expect(store.userLibraries[0].items).toEqual([]);
    expect(await store.deleteLibrary(id)).toBe(true);
    expect(store.userLibraries).toEqual([]);
  });

  it("says why it can't work in the browser preview", async () => {
    const { store } = setup(previewArt);
    await store.load();
    expect(store.available).toBe(false);
    expect(store.sections).toEqual([]);
    expect(await store.place("built-in", "square", { x: 0, y: 0 })).toBe(false);
    expect(store.notice).toEqual({ kind: "error", text: PREVIEW_NO_ART });
  });
});
