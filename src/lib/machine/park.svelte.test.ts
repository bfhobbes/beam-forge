import { describe, expect, it, vi } from "vite-plus/test";
import { render } from "svelte/server";
import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { Point } from "#lib/bindings/project/Point.js";
import JobPanel from "./JobPanel.svelte";
import { machineJob } from "./job.svelte.js";
import { ParkFields } from "./park.svelte.js";

const NOT_HOMED = "Didn't move to the park position: home the machine first.";

describe("ParkFields", () => {
  it("starts from the saved park position, or off", () => {
    const parkHere = vi.fn<() => Promise<Point>>();
    expect(new ParkFields({ x: -150, y: -5 }, parkHere).position).toEqual({ x: -150, y: -5 });
    expect(new ParkFields(null, parkHere).position).toBeNull();
  });

  it("saves what the fields say, and nothing half-filled", () => {
    const park = new ParkFields(null, vi.fn<() => Promise<Point>>());
    expect(park.changedFrom(null)).toBe(false);

    park.x = -120;
    expect(park.position).toBeUndefined();
    expect(park.changedFrom(null)).toBe(true);
    park.y = "-7.5";
    expect(park.position).toEqual({ x: -120, y: -7.5 });
    expect(park.changedFrom(null)).toBe(true);
    expect(park.changedFrom({ x: -120, y: -7.5 })).toBe(false);
    park.y = "abc";
    expect(park.position).toBeUndefined();
  });

  it("uses the head's current machine position", async () => {
    const parkHere = vi.fn(async () => ({ x: -200.5, y: -3 }));
    const park = new ParkFields({ x: -1, y: -1 }, parkHere);

    expect(await park.useCurrent()).toBe(true);

    expect(parkHere).toHaveBeenCalledOnce();
    expect(park.position).toEqual({ x: -200.5, y: -3 });
    expect(park.changedFrom({ x: -1, y: -1 })).toBe(true);
  });

  it("says why it couldn't use the current position, and keeps the fields", async () => {
    const park = new ParkFields({ x: -1, y: -1 }, async () => {
      throw new Error("Home the machine first: until then its position isn't known.");
    });

    expect(await park.useCurrent()).toBe(false);

    expect(park.error).toMatch(/^Home the machine first/);
    expect(park.position).toEqual({ x: -1, y: -1 });
  });

  it("clears to turn parking off", () => {
    const park = new ParkFields({ x: -150, y: -5 }, vi.fn<() => Promise<Point>>());
    park.error = "stale";

    park.clear();

    expect(park.position).toBeNull();
    expect(park.error).toBe("");
    expect(park.changedFrom({ x: -150, y: -5 })).toBe(true);
    expect(park.changedFrom(null)).toBe(false);
  });
});

describe("Job panel", () => {
  it("shows the note a finished job carries", () => {
    const finished: JobProgress = {
      name: "cut.gcode",
      state: { state: "finished" },
      acknowledged: 3,
      total: 3,
      elapsedMs: 1200,
      note: NOT_HOMED,
    };
    machineJob.progress = finished;
    try {
      const { body } = render(JobPanel);
      expect(body).toContain("Finished");
      expect(body).toContain("home the machine first");
    } finally {
      machineJob.progress = null;
    }
  });
});
