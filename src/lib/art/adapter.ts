import { invoke } from "@tauri-apps/api/core";
import type { ArtAdded } from "#lib/bindings/art/ArtAdded.js";
import type { ArtCatalog } from "#lib/bindings/art/ArtCatalog.js";
import type { ArtImported } from "#lib/bindings/art/ArtImported.js";
import type { ArtItem } from "#lib/bindings/art/ArtItem.js";
import type { ArtTarget } from "#lib/bindings/art/ArtTarget.js";
import type { SavedArt } from "#lib/bindings/art/SavedArt.js";
import type { ImportedPath } from "#lib/bindings/ImportedPath.js";
import { desktop } from "#lib/desktop/platform.js";

/** Typed access to the art library commands in `src-tauri/src/art.rs`. */
export interface ArtAdapter {
  /** False in the browser preview, which has no art library. */
  readonly available: boolean;
  /** Every library's items, without geometry. */
  catalog(): Promise<ArtCatalog>;
  /** One item with its paths. */
  item(library: string, id: string): Promise<ArtItem>;
  /** Asks for SVG/DXF files, or a folder of them, and copies them in; null if cancelled. */
  add(target: ArtTarget, folder: boolean): Promise<ArtAdded | null>;
  /**
   * Asks for LightBurn art libraries (`.lbart`) and imports each as its own
   * library, replacing an earlier import of the same file; null if cancelled.
   */
  importLightBurn(): Promise<ArtImported | null>;
  /** Saves paths (a flattened selection) as a new item. */
  save(target: ArtTarget, name: string, category: string, paths: ImportedPath[]): Promise<SavedArt>;
  deleteItem(library: string, id: string): Promise<ArtCatalog>;
  deleteLibrary(id: string): Promise<ArtCatalog>;
}

export const desktopArt: ArtAdapter = {
  available: true,
  catalog: () => invoke<ArtCatalog>("art_catalog"),
  item: (library, id) => invoke<ArtItem>("art_item", { library, id }),
  add: (target, folder) => invoke<ArtAdded | null>("art_add", { target, folder }),
  importLightBurn: () => invoke<ArtImported | null>("art_import_lightburn"),
  save: (target, name, category, paths) =>
    invoke<SavedArt>("art_save", { target, name, category, paths }),
  deleteItem: (library, id) => invoke<ArtCatalog>("art_delete_item", { library, id }),
  deleteLibrary: (id) => invoke<ArtCatalog>("art_delete_library", { id }),
};

export const PREVIEW_NO_ART =
  "Browser preview: the art library needs the desktop app (npm run desktop:dev).";

const unavailable = () => Promise.reject(new Error(PREVIEW_NO_ART));

// The browser preview has no Rust side: an empty catalogue, and changes say why.
export const previewArt: ArtAdapter = {
  available: false,
  catalog: async () => ({ libraries: [], problems: [] }),
  item: unavailable,
  add: unavailable,
  importLightBurn: unavailable,
  save: unavailable,
  deleteItem: unavailable,
  deleteLibrary: unavailable,
};

export const artAdapter = desktop ? desktopArt : previewArt;
