import type { ImportedPath } from "#lib/bindings/ImportedPath.js";
import type { Point } from "#lib/document/model.js";
import { pathBounds } from "./place.js";

export interface Thumbnail {
  /** SVG `viewBox`, in SVG's Y-down space. */
  viewBox: string;
  /** One `d` attribute for every path, Y flipped so the art reads upright. */
  d: string;
}

function n(value: number): string {
  return String(Math.round(value * 1000) / 1000);
}

/**
 * The art as SVG path data, for a thumbnail. World Y is up and SVG's is
 * down, so Y is negated; the view box pads the art by 4% of its size.
 */
export function thumbnail(paths: readonly ImportedPath[]): Thumbnail | null {
  const bounds = pathBounds(paths);
  if (!bounds) return null;
  const p = ({ x, y }: Point) => `${n(x)} ${n(-y)}`;
  const parts: string[] = [];
  for (const subpath of paths.flatMap((path) => path.subpaths)) {
    parts.push(`M${p(subpath.start)}`);
    for (const segment of subpath.segments) {
      if (segment.kind === "line") parts.push(`L${p(segment.to)}`);
      else if (segment.kind === "quad") parts.push(`Q${p(segment.control)} ${p(segment.to)}`);
      else parts.push(`C${p(segment.control1)} ${p(segment.control2)} ${p(segment.to)}`);
    }
    if (subpath.closed) parts.push("Z");
  }
  const width = bounds.maxX - bounds.minX;
  const height = bounds.maxY - bounds.minY;
  const pad = Math.max(width, height, 1e-3) * 0.04;
  const viewBox = [bounds.minX - pad, -bounds.maxY - pad, width + 2 * pad, height + 2 * pad]
    .map(n)
    .join(" ");
  return { viewBox, d: parts.join(" ") };
}
