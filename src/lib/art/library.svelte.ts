import { SvelteMap } from "svelte/reactivity";
import { fuzzyScore } from "#lib/actions/fuzzy.js";
import type { ArtCatalog } from "#lib/bindings/art/ArtCatalog.js";
import type { ArtItem } from "#lib/bindings/art/ArtItem.js";
import type { ArtItemInfo } from "#lib/bindings/art/ArtItemInfo.js";
import type { ArtLibraryInfo } from "#lib/bindings/art/ArtLibraryInfo.js";
import type { ArtTarget } from "#lib/bindings/art/ArtTarget.js";
import { DocumentError } from "#lib/document/commands.js";
import { drawingLayer } from "#lib/document/drawing-layer.svelte.js";
import { editor as appEditor, type DocumentEditor } from "#lib/document/editor.svelte.js";
import type { Point } from "#lib/document/model.js";
import { selection as appSelection, type Selection } from "#lib/document/selection.svelte.js";
import { artAdapter, type ArtAdapter } from "./adapter.js";
import { planPlacement, selectionPaths, type LayerForNewShape } from "./place.js";

export interface ArtCategory {
  name: string;
  items: ArtItemInfo[];
}

/** A library's items that match the search, by category. */
export interface ArtSection {
  library: ArtLibraryInfo;
  categories: ArtCategory[];
}

export interface ArtNotice {
  kind: "done" | "error";
  text: string;
}

/** A fetched item, or why it couldn't be. */
export type LoadedItem = { item: ArtItem } | { error: string };

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

function key(library: string, id: string): string {
  return `${library}\u0000${id}`;
}

/**
 * Items in order, grouped by category in order of first appearance. A
 * library with no categories at all (a LightBurn import) is one group named
 * "", which the panel shows without a heading; otherwise uncategorised items
 * are "Other".
 */
function byCategory(items: readonly ArtItemInfo[]): ArtCategory[] {
  const categories = new Map<string, ArtItemInfo[]>();
  for (const item of items) {
    categories.set(item.category, [...(categories.get(item.category) ?? []), item]);
  }
  const named = categories.size > 1;
  return [...categories].map(([name, list]) => ({
    name: name || (named ? "Other" : ""),
    items: list,
  }));
}

/**
 * The art library panel's state: the catalogue, the search, items fetched
 * for thumbnails and placing, and the changes the user makes. Placing an
 * item is one undoable command that selects what it placed.
 */
export class ArtLibraryStore {
  catalog = $state.raw<ArtCatalog>({ libraries: [], problems: [] });
  loaded = $state(false);
  query = $state("");
  busy = $state(false);
  notice = $state.raw<ArtNotice | null>(null);

  readonly #adapter: ArtAdapter;
  readonly #editor: DocumentEditor;
  readonly #selection: Selection;
  readonly #layer: LayerForNewShape;
  readonly #items = new SvelteMap<string, LoadedItem>();
  readonly #pending = new Map<string, Promise<ArtItem>>();

  constructor(
    adapter: ArtAdapter,
    editor: DocumentEditor,
    selection: Selection,
    layer: LayerForNewShape = (doc) => drawingLayer.forNewShape(doc),
  ) {
    this.#adapter = adapter;
    this.#editor = editor;
    this.#selection = selection;
    this.#layer = layer;
  }

  /** False in the browser preview. */
  get available(): boolean {
    return this.#adapter.available;
  }

  /** User libraries, which new items can go into. */
  get userLibraries(): ArtLibraryInfo[] {
    return this.catalog.libraries.filter((library) => !library.builtIn);
  }

  /** The libraries' items matching `query` by name, best first while searching. */
  get sections(): ArtSection[] {
    const query = this.query.trim();
    return this.catalog.libraries.flatMap((library) => {
      let items = library.items;
      if (query) {
        items = items
          .map((item) => ({ item, score: fuzzyScore(query, item.name) }))
          .filter((entry) => entry.score !== null)
          .sort((a, b) => b.score! - a.score!)
          .map((entry) => entry.item);
        if (items.length === 0) return [];
      }
      return [{ library, categories: byCategory(items) }];
    });
  }

  /** Reads the catalogue once; `reload` reads it again. */
  async load(): Promise<void> {
    if (this.loaded) return;
    await this.reload();
  }

  async reload(): Promise<void> {
    await this.#change(async () => {
      this.#setCatalog(await this.#adapter.catalog());
      this.loaded = true;
    });
  }

  /** The item if it has been fetched (reactive), else undefined. */
  loadedItem(library: string, id: string): LoadedItem | undefined {
    return this.#items.get(key(library, id));
  }

  /** Fetches an item once and keeps it. */
  item(library: string, id: string): Promise<ArtItem> {
    const k = key(library, id);
    const loaded = this.#items.get(k);
    if (loaded && "item" in loaded) return Promise.resolve(loaded.item);
    let pending = this.#pending.get(k);
    if (!pending) {
      pending = this.#adapter.item(library, id).then(
        (item) => {
          this.#items.set(k, { item });
          return item;
        },
        (cause) => {
          this.#items.set(k, { error: message(cause) });
          throw cause;
        },
      );
      pending.finally(() => this.#pending.delete(k)).catch(() => {});
      this.#pending.set(k, pending);
    }
    return pending;
  }

  /** Places an item centred on `at` (world mm) and selects it. */
  async place(library: string, id: string, at: Point): Promise<boolean> {
    this.notice = null;
    try {
      const item = await this.item(library, id);
      const plan = planPlacement(item, this.#editor.doc, at, this.#layer);
      if (!this.#editor.execute(plan.command)) {
        this.notice = { kind: "error", text: "Can't place art while an update installs." };
        return false;
      }
      this.#selection.set([plan.object.id]);
      return true;
    } catch (cause) {
      if (cause instanceof DocumentError) console.warn("Art placement refused", cause);
      this.notice = { kind: "error", text: message(cause) };
      return false;
    }
  }

  /**
   * Asks for files (or a folder) and copies them into `target`. The
   * library's id, or null if cancelled or failed.
   */
  async add(target: ArtTarget, folder: boolean): Promise<string | null> {
    return this.#change(async () => {
      const result = await this.#adapter.add(target, folder);
      if (!result) return null;
      this.#replaceLibrary(result.library);
      const items = `${result.added} ${result.added === 1 ? "item" : "items"}`;
      const notes = result.notes.length ? ` ${result.notes.join(" ")}` : "";
      this.notice = { kind: "done", text: `Added ${items} to “${result.library.name}”.${notes}` };
      return result.library.id;
    });
  }

  /**
   * Asks for LightBurn art libraries and imports them. Whether any art came
   * in; `notice` says what was imported, replaced and left out.
   */
  async importLightBurn(): Promise<boolean> {
    const done = await this.#change(async () => {
      const result = await this.#adapter.importLightBurn();
      if (!result) return false;
      for (const added of result.libraries) {
        this.#replaceLibrary(added.library);
        // A re-import reuses item ids for new art: forget the old geometry.
        for (const k of this.#items.keys()) {
          if (k.startsWith(key(added.library.id, ""))) this.#items.delete(k);
        }
      }
      const lines = result.libraries.map((added) => {
        const items = `${added.added} ${added.added === 1 ? "item" : "items"}`;
        const replaced = added.replaced ? `, replacing ${added.replaced} from before` : "";
        const notes = added.notes.length ? ` ${added.notes.join(" ")}` : "";
        return `Imported ${items} into “${added.library.name}”${replaced}.${notes}`;
      });
      const failed = result.failed.map((reason) => `Couldn’t import ${reason}`);
      this.notice = {
        kind: result.libraries.length > 0 ? "done" : "error",
        text: [...lines, ...failed].join(" "),
      };
      return result.libraries.length > 0;
    });
    return done ?? false;
  }

  /** Whether some objects are selected to save. */
  get canSaveSelection(): boolean {
    return this.#selection.ids.length > 0;
  }

  /**
   * Saves the selection, flattened, as a new item in `target`. The
   * library's id, or null if it failed.
   */
  async saveSelection(target: ArtTarget, name: string, category: string): Promise<string | null> {
    const paths = selectionPaths(this.#editor.doc, this.#selection.ids);
    if (paths.length === 0) {
      this.notice = { kind: "error", text: "Select something with an outline to save." };
      return null;
    }
    return this.#change(async () => {
      const result = await this.#adapter.save(target, name, category, paths);
      this.#replaceLibrary(result.library);
      this.notice = {
        kind: "done",
        text: `Saved “${result.item.name}” to “${result.library.name}”.`,
      };
      return result.library.id;
    });
  }

  async deleteItem(library: string, id: string): Promise<boolean> {
    const done = await this.#change(async () => {
      this.#setCatalog(await this.#adapter.deleteItem(library, id));
      this.#items.delete(key(library, id));
      return true;
    });
    return done ?? false;
  }

  async deleteLibrary(id: string): Promise<boolean> {
    const done = await this.#change(async () => {
      this.#setCatalog(await this.#adapter.deleteLibrary(id));
      return true;
    });
    return done ?? false;
  }

  dismiss(): void {
    this.notice = null;
  }

  #setCatalog(catalog: ArtCatalog) {
    this.catalog = catalog;
    if (catalog.problems.length > 0) {
      this.notice = {
        kind: "error",
        text: `Some art libraries couldn't be read: ${catalog.problems.join(" ")}`,
      };
    }
  }

  /** Puts a changed library into the catalogue, adding it if it is new. */
  #replaceLibrary(library: ArtLibraryInfo) {
    const libraries = this.catalog.libraries;
    const index = libraries.findIndex((other) => other.id === library.id);
    const next =
      index === -1
        ? [...libraries, library]
        : libraries.map((other, i) => (i === index ? library : other));
    const [builtIn, users] = [next.filter((l) => l.builtIn), next.filter((l) => !l.builtIn)];
    users.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
    this.catalog = { ...this.catalog, libraries: [...builtIn, ...users] };
  }

  async #change<T>(work: () => Promise<T>): Promise<T | null> {
    if (this.busy) return null;
    this.busy = true;
    this.notice = null;
    try {
      return await work();
    } catch (cause) {
      this.notice = { kind: "error", text: message(cause) };
      return null;
    } finally {
      this.busy = false;
    }
  }
}

export const artLibrary = new ArtLibraryStore(artAdapter, appEditor, appSelection);
