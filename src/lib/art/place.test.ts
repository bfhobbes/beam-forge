import { describe, expect, it } from "vite-plus/test";
import type { ArtItem } from "#lib/bindings/art/ArtItem.js";
import type { ImportedPath } from "#lib/bindings/ImportedPath.js";
import { selectionBounds } from "#lib/canvas/arrange.js";
import { applyCommand } from "#lib/document/commands.js";
import { DrawingLayer } from "#lib/document/drawing-layer.svelte.js";
import { layerForSlot } from "#lib/document/layers.js";
import {
  emptyDocument,
  type DesignDocument,
  type GroupObject,
  type PathObject,
} from "#lib/document/model.js";
import { IDENTITY, multiply, rotate, scale, translate } from "#lib/document/transform.js";
import { centredOn, pathBounds, planPlacement, selectionPaths } from "./place.js";
import { thumbnail } from "./thumbnail.js";

function square(size: number, color = "#000000", x = 0, y = 0): ImportedPath {
  return {
    name: "",
    color,
    subpaths: [
      {
        start: { x, y },
        segments: [
          { kind: "line", to: { x: x + size, y } },
          { kind: "line", to: { x: x + size, y: y + size } },
          { kind: "line", to: { x, y: y + size } },
        ],
        closed: true,
      },
    ],
  };
}

function item(paths: ImportedPath[], name = "Square"): ArtItem {
  return { id: "square", name, category: "Shapes", paths };
}

function ids() {
  let next = 0;
  return () => `id-${++next}`;
}

const layer = new DrawingLayer();
const forNewShape = (doc: DesignDocument) => layer.forNewShape(doc);

describe("placing art", () => {
  it("centres the item on the point at its own size, in one step", () => {
    const plan = planPlacement(
      item([square(20, "#000000", 100, 50)]),
      emptyDocument(),
      { x: 30, y: 40 },
      forNewShape,
      ids(),
    );
    const { doc, inverse } = applyCommand(emptyDocument(), plan.command);
    expect(doc.objects).toEqual([plan.object]);
    expect(plan.object).toMatchObject({ type: "path", name: "Square", transform: IDENTITY });
    expect(selectionBounds(doc, [plan.object.id])).toEqual({
      minX: 20,
      minY: 30,
      maxX: 40,
      maxY: 50,
    });
    // A document with no layers gets one, in the same undo step.
    expect(doc.layers).toHaveLength(1);
    expect(applyCommand(doc, inverse).doc).toEqual(emptyDocument());
  });

  it("puts single-colour art on the current drawing layer", () => {
    const red = layerForSlot(emptyDocument(), 1);
    const blue = layerForSlot({ ...emptyDocument(), layers: [red] }, 0);
    const start: DesignDocument = { ...emptyDocument(), layers: [red, blue] };
    const picked = new DrawingLayer();
    picked.id = blue.id;
    const plan = planPlacement(
      item([square(5, "#000000"), square(5, "#000000", 10)], "Pair"),
      start,
      { x: 0, y: 0 },
      (doc) => picked.forNewShape(doc),
      ids(),
    );
    const group = plan.object as GroupObject;
    expect(group).toMatchObject({ type: "group", name: "Pair", layerId: blue.id });
    expect(group.children.map((child) => child.layerId)).toEqual([blue.id, blue.id]);
    expect(applyCommand(start, plan.command).doc.layers).toEqual(start.layers);
  });

  it("keeps several colours apart on matching layers, as an import does", () => {
    const plan = planPlacement(
      item([square(5, "#ff0000"), square(5, "#0000ff", 10)], "Badge"),
      emptyDocument(),
      { x: 0, y: 0 },
      forNewShape,
      ids(),
    );
    const { doc } = applyCommand(emptyDocument(), plan.command);
    const group = plan.object as GroupObject;
    const colors = group.children.map(
      (child) => doc.layers.find((candidate) => candidate.id === child.layerId)?.color,
    );
    expect(colors).toEqual(["#ff0000", "#0000ff"]);
  });
});

describe("saving the selection as art", () => {
  it("flattens shapes and groups with their transforms, coloured by layer", () => {
    const red = layerForSlot(emptyDocument(), 1);
    const rect = {
      type: "rect",
      id: "r",
      name: "Box",
      layerId: red.id,
      transform: translate(10, 0),
      width: 4,
      height: 2,
      cornerRadius: 0,
    } as const;
    const inner: PathObject = {
      type: "path",
      id: "p",
      name: "Tick",
      layerId: red.id,
      transform: IDENTITY,
      subpaths: square(1).subpaths,
    };
    const group: GroupObject = {
      type: "group",
      id: "g",
      name: "Group",
      layerId: red.id,
      transform: multiply(translate(0, 5), scale(2)),
      children: [inner],
    };
    const doc: DesignDocument = { ...emptyDocument(), layers: [red], objects: [rect, group] };
    // Selection order doesn't matter: paths come out bottom to top.
    const paths = selectionPaths(doc, ["g", "r"]);
    expect(paths.map((path) => [path.name, path.color])).toEqual([
      ["Box", "#ff0000"],
      ["Tick", "#ff0000"],
    ]);
    expect(pathBounds([paths[0]])).toEqual({ minX: 10, minY: 0, maxX: 14, maxY: 2 });
    expect(pathBounds([paths[1]])).toEqual({ minX: 0, minY: 5, maxX: 2, maxY: 7 });
  });

  it("round-trips: placing saved art reproduces the selection's outline", () => {
    const red = layerForSlot(emptyDocument(), 1);
    const shape: PathObject = {
      type: "path",
      id: "p",
      name: "Shape",
      layerId: red.id,
      transform: multiply(translate(50, 50), rotate(Math.PI / 4)),
      subpaths: square(10).subpaths,
    };
    const doc: DesignDocument = { ...emptyDocument(), layers: [red], objects: [shape] };
    const before = selectionBounds(doc, ["p"])!;
    const plan = planPlacement(
      item(selectionPaths(doc, ["p"])),
      emptyDocument(),
      { x: 0, y: 0 },
      forNewShape,
      ids(),
    );
    const after = selectionBounds(applyCommand(emptyDocument(), plan.command).doc, [
      plan.object.id,
    ])!;
    expect(after.maxX - after.minX).toBeCloseTo(before.maxX - before.minX, 9);
    expect(after.maxY - after.minY).toBeCloseTo(before.maxY - before.minY, 9);
  });
});

describe("art helpers", () => {
  it("centres paths on a point", () => {
    expect(pathBounds(centredOn([square(4, "#000000", 7, 9)], { x: 0, y: 0 }))).toEqual({
      minX: -2,
      minY: -2,
      maxX: 2,
      maxY: 2,
    });
    expect(pathBounds([])).toBeNull();
  });

  it("draws a thumbnail upright with a padded view box", () => {
    const picture = thumbnail([square(10)])!;
    expect(picture.d).toBe("M0 0 L10 0 L10 -10 L0 -10 Z");
    expect(picture.viewBox).toBe("-0.4 -10.4 10.8 10.8");
    expect(thumbnail([])).toBeNull();
  });
});
