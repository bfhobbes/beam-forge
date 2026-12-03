import type { Point } from "#lib/bindings/project/Point.js";

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

type Field = number | string | null | undefined;

function value(field: Field): number | null | undefined {
  if (field === null || field === undefined || field === "") return null;
  const number = Number(field);
  return Number.isFinite(number) ? number : undefined;
}

/**
 * The profile editor's "Park after job" fields: where the head goes once a
 * job finishes, in machine coordinates (mm). Both empty turns parking off.
 */
export class ParkFields {
  x = $state<Field>(null);
  y = $state<Field>(null);
  /** Why the head's position couldn't be taken, until the next try. */
  error = $state("");
  readonly #parkHere: () => Promise<Point>;

  /** `parkHere` reads the head's machine position (see `MachineControl.parkHere`). */
  constructor(saved: Point | null, parkHere: () => Promise<Point>) {
    this.x = saved?.x ?? null;
    this.y = saved?.y ?? null;
    this.#parkHere = parkHere;
  }

  /** The position to save: null when parking is off, undefined while only one field is filled. */
  get position(): Point | null | undefined {
    const x = value(this.x);
    const y = value(this.y);
    if (x === null && y === null) return null;
    if (x === null || x === undefined || y === null || y === undefined) return undefined;
    return { x, y };
  }

  /** Whether the fields say something other than `saved`. */
  changedFrom(saved: Point | null): boolean {
    const position = this.position;
    if (position === undefined) return true;
    return position?.x !== saved?.x || position?.y !== saved?.y;
  }

  /** Fills the fields with the head's machine position. Returns whether it could. */
  async useCurrent(): Promise<boolean> {
    this.error = "";
    try {
      const at = await this.#parkHere();
      this.x = at.x;
      this.y = at.y;
      return true;
    } catch (cause) {
      this.error = message(cause);
      return false;
    }
  }

  /** Turns parking off. */
  clear(): void {
    this.x = null;
    this.y = null;
    this.error = "";
  }
}
