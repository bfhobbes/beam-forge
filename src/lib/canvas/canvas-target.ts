import type { Point } from "#lib/document/model.js";

/** What the design canvas tells other panels about where things land on it. */
export interface CanvasTarget {
  /** The world point (mm) at the middle of the visible canvas, or null before it has a size. */
  centre(): Point | null;
  /**
   * The world point (mm) under a viewport position (`clientX`, `clientY`),
   * or null if that position isn't over the canvas.
   */
  worldAt(client: Point): Point | null;
}

let current: CanvasTarget | null = null;

/**
 * The mounted design canvas, for panels that place things on it (the art
 * library). `register` returns the cleanup that unregisters it.
 */
export const canvasTarget = {
  register(target: CanvasTarget): () => void {
    current = target;
    return () => {
      if (current === target) current = null;
    };
  },
  centre(): Point | null {
    return current?.centre() ?? null;
  },
  worldAt(client: Point): Point | null {
    return current?.worldAt(client) ?? null;
  },
};
