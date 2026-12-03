/**
 * PROTOTYPE (#67, branch prototype/workspace-modes, never merged).
 *
 * The workspace mode, a fake toolpath planner for the browser preview and a
 * simulated job, so the Prepare / Preview / Machine split can be clicked
 * through without the desktop app or a machine.
 */
import type { Toolpath } from "#lib/bindings/gcode/Toolpath.js";
import type { Move } from "#lib/bindings/plan/Move.js";
import { selectionBounds } from "#lib/canvas/arrange.js";
import type { DesignDocument } from "#lib/document/model.js";
import { atFeedRate } from "#lib/toolpath/fixtures.js";

export type Mode = "prepare" | "preview" | "machine";
export const MODES: readonly { id: Mode; label: string; key: string }[] = [
  { id: "prepare", label: "Prepare", key: "1" },
  { id: "preview", label: "Preview", key: "2" },
  { id: "machine", label: "Machine", key: "3" },
];

class Workspace {
  mode = $state<Mode>("prepare");
  /** Prototype setting: switch to Machine when a job starts. */
  autoSwitch = $state(true);
  go(mode: Mode) {
    this.mode = mode;
  }
}
export const workspace = new Workspace();

/** A rough toolpath from each object's bounds: outlines, and scan lines on Fill layers. */
export function fakeToolpath(doc: DesignDocument): Toolpath {
  const layers = doc.layers
    .map((layer) => {
      const moves: Move[] = [];
      for (const object of doc.objects.filter((o) => o.layerId === layer.id)) {
        const b = selectionBounds(doc, [object.id]);
        if (!b) continue;
        const cut = (x: number, y: number): Move => ({
          kind: "cut",
          to: { x, y },
          power: layer.maxPower,
          speed: layer.speed,
        });
        if (layer.mode === "fill") {
          let left = true;
          for (let y = b.minY; y <= b.maxY; y += Math.max(0.8, (b.maxY - b.minY) / 60)) {
            moves.push({ kind: "rapid", to: { x: left ? b.minX : b.maxX, y } });
            moves.push(cut(left ? b.maxX : b.minX, y));
            left = !left;
          }
        } else if (object.type === "ellipse") {
          const cx = (b.minX + b.maxX) / 2;
          const cy = (b.minY + b.maxY) / 2;
          const rx = (b.maxX - b.minX) / 2;
          const ry = (b.maxY - b.minY) / 2;
          moves.push({ kind: "rapid", to: { x: cx + rx, y: cy } });
          for (let i = 1; i <= 48; i++) {
            const a = (i / 48) * Math.PI * 2;
            moves.push(cut(cx + rx * Math.cos(a), cy + ry * Math.sin(a)));
          }
        } else {
          moves.push({ kind: "rapid", to: { x: b.minX, y: b.minY } });
          moves.push(cut(b.maxX, b.minY), cut(b.maxX, b.maxY), cut(b.minX, b.maxY));
          moves.push(cut(b.minX, b.minY));
        }
      }
      return { layerId: layer.id, airAssist: false, moves };
    })
    .filter((layer) => layer.moves.length > 0);
  if (layers.length === 0) throw new Error("Nothing to cut: draw something in Prepare.");
  return atFeedRate({ start: { x: 0, y: 0 }, layers }, 6000);
}

/** A simulated job over a toolpath, advancing in wall-clock time × `speed`. */
class FakeJob {
  name = $state("");
  toolpath = $state.raw<Toolpath | null>(null);
  completed = $state(0);
  elapsed = $state(0);
  state = $state<"idle" | "running" | "paused" | "finished" | "stopped">("idle");
  speed = 4;
  #timer: ReturnType<typeof setInterval> | null = null;

  get active() {
    return this.state === "running" || this.state === "paused";
  }
  get total() {
    return this.toolpath?.moveSeconds.length ?? 0;
  }
  get duration() {
    return this.toolpath?.estimate.seconds ?? 0;
  }
  get fraction() {
    return this.duration > 0 ? Math.min(1, this.elapsed / this.duration) : 0;
  }
  get remaining() {
    return Math.max(0, this.duration - this.elapsed);
  }

  start(name: string, toolpath: Toolpath) {
    this.name = name;
    this.toolpath = toolpath;
    this.completed = 0;
    this.elapsed = 0;
    this.state = "running";
    this.#tick();
  }
  pause() {
    if (this.state === "running") this.state = "paused";
  }
  resume() {
    if (this.state === "paused") this.state = "running";
  }
  stop() {
    this.state = "stopped";
    this.#clear();
  }
  #clear() {
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
  }
  #tick() {
    this.#clear();
    this.#timer = setInterval(() => {
      if (this.state !== "running" || !this.toolpath) return;
      this.elapsed += 0.1 * this.speed;
      let t = 0;
      let n = 0;
      for (const s of this.toolpath.moveSeconds) {
        if (t + s > this.elapsed) break;
        t += s;
        n++;
      }
      this.completed = n;
      if (this.elapsed >= this.duration) {
        this.completed = this.total;
        this.state = "finished";
        this.#clear();
      }
    }, 100);
  }
}
export const fakeJob = new FakeJob();

export function clock(seconds: number): string {
  const s = Math.round(seconds);
  const m = Math.floor(s / 60);
  return `${m}:${String(s % 60).padStart(2, "0")}`;
}
