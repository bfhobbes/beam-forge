import type { ArtItem } from "#lib/bindings/art/ArtItem.js";
import type { ImportedPath } from "#lib/bindings/ImportedPath.js";
import { selectionBounds } from "#lib/canvas/arrange.js";
import { batch, insert, type Command } from "#lib/document/commands.js";
import {
  emptyDocument,
  newId,
  type CutLayer,
  type DesignDocument,
  type PathObject,
  type Point,
  type SceneObject,
} from "#lib/document/model.js";
import { outline, transformSubpath } from "#lib/document/shapes.js";
import { IDENTITY, multiply, translate, type Transform } from "#lib/document/transform.js";
import type { Bounds } from "#lib/canvas/view.js";
import { planImport } from "#lib/import/drawing.js";

/** The layer a new shape goes on (see `DrawingLayer.forNewShape`). */
export type LayerForNewShape = (doc: DesignDocument) => { layer: CutLayer; add: Command | null };

export interface ArtPlacement {
  /** One undoable step: the new layers (if any) and the placed object. */
  command: Command;
  /** The placed top-level object, to select. */
  object: SceneObject;
}

/** World bounds of some paths, or null if they have no extent. */
export function pathBounds(paths: readonly ImportedPath[]): Bounds | null {
  const objects = paths.map((path, index): PathObject => ({
    type: "path",
    id: String(index),
    name: "",
    layerId: "",
    transform: IDENTITY,
    subpaths: path.subpaths,
  }));
  return selectionBounds(
    { ...emptyDocument(), objects },
    objects.map((object) => object.id),
  );
}

/** `paths` moved so their bounding box is centred on `at`. */
export function centredOn(paths: readonly ImportedPath[], at: Point): ImportedPath[] {
  const bounds = pathBounds(paths);
  if (!bounds) return [...paths];
  const by = translate(
    at.x - (bounds.minX + bounds.maxX) / 2,
    at.y - (bounds.minY + bounds.maxY) / 2,
  );
  return paths.map((path) => ({
    ...path,
    subpaths: path.subpaths.map((subpath) => transformSubpath(by, subpath)),
  }));
}

/**
 * Places an art item centred on `at`, at its own size. Single-colour art
 * (all the built-ins) goes on the current drawing layer, like a drawn
 * shape; art in several colours keeps them apart, mapping each colour to a
 * layer as an import does.
 */
export function planPlacement(
  item: ArtItem,
  doc: DesignDocument,
  at: Point,
  layerForNewShape: LayerForNewShape,
  makeId: () => string = newId,
): ArtPlacement {
  const paths = centredOn(item.paths, at);
  const colors = new Set(paths.map((path) => path.color));
  if (colors.size > 1) {
    const plan = planImport(
      {
        format: "svg",
        paths,
        width: 0,
        height: 0,
        segments: 0,
        dpi: null,
        dpiReason: null,
        units: null,
        skipped: 0,
        substitutedFonts: [],
      },
      item.name,
      doc,
      makeId,
    );
    return { command: plan.command, object: plan.object };
  }
  const { layer, add } = layerForNewShape(doc);
  const objects = paths.map((path, index): PathObject => ({
    type: "path",
    id: makeId(),
    name: path.name || `${item.name} ${index + 1}`,
    layerId: layer.id,
    transform: IDENTITY,
    subpaths: path.subpaths,
  }));
  const object: SceneObject =
    objects.length === 1
      ? { ...objects[0], name: item.name }
      : {
          type: "group",
          id: makeId(),
          name: item.name,
          layerId: layer.id,
          transform: IDENTITY,
          children: objects,
        };
  return { command: add ? batch([add, insert([object])]) : insert([object]), object };
}

/**
 * The selected objects as art paths in world mm: shapes and text become
 * their outlines, transforms (groups' included) are applied, and each path
 * takes its layer's colour so a placed copy can land on matching layers.
 */
export function selectionPaths(doc: DesignDocument, ids: readonly string[]): ImportedPath[] {
  const colors = new Map(doc.layers.map((layer) => [layer.id, layer.color]));
  const paths: ImportedPath[] = [];
  const visit = (object: SceneObject, parent: Transform) => {
    const transform = multiply(parent, object.transform);
    if (object.type === "group") {
      for (const child of object.children) visit(child, transform);
      return;
    }
    const subpaths = outline(object).map((subpath) => transformSubpath(transform, subpath));
    if (subpaths.length === 0) return;
    paths.push({ name: object.name, color: colors.get(object.layerId) ?? "#000000", subpaths });
  };
  // Document order, bottom to top, whatever order they were selected in.
  const wanted = new Set(ids);
  for (const object of doc.objects) if (wanted.has(object.id)) visit(object, IDENTITY);
  return paths;
}
