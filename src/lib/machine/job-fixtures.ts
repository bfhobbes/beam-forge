import { vi } from "vite-plus/test";
import type { JobProgress } from "#lib/bindings/JobProgress.js";
import type { JobState } from "#lib/bindings/JobState.js";
import type { MachineProfile } from "#lib/bindings/MachineProfile.js";
import type { OverrideKind } from "#lib/bindings/OverrideKind.js";
import type { PickedFile } from "#lib/bindings/PickedFile.js";
import type { Preflight } from "#lib/bindings/Preflight.js";
import type { PreflightCheckId } from "#lib/bindings/PreflightCheckId.js";
import type { FrameShape } from "#lib/bindings/gcode/FrameShape.js";
import type { RunPlan } from "#lib/bindings/gcode/RunPlan.js";
import { atFeedRate } from "#lib/toolpath/fixtures.js";
import type { FrameRequest, JobAdapter } from "./job-adapter.js";

/** Test fixtures for `MachineJob`: progress reports, a run plan and a fake job adapter. */

export function progress(
  state: JobState,
  acknowledged = 0,
  total: number | null = 40,
): JobProgress {
  return { name: "sample-job.gc", state, acknowledged, total, elapsedMs: 0 };
}

/** A square, 10 mm a side at 600 mm/min (a second each), after a rapid to its corner; G0/G1 on lines 4-8. */
export function squarePlan(name = "Tag"): RunPlan {
  const cut = (x: number, y: number) => ({
    kind: "cut" as const,
    to: { x, y },
    power: 50,
    speed: 600,
  });
  return {
    name,
    toolpath: atFeedRate(
      {
        start: { x: 0, y: 0 },
        layers: [
          {
            layerId: "a",
            airAssist: false,
            moves: [
              { kind: "rapid", to: { x: 10, y: 10 } },
              cut(20, 10),
              cut(20, 20),
              cut(10, 20),
              cut(10, 10),
            ],
          },
        ],
      },
      6000,
    ),
    moveLines: [4, 5, 6, 7, 8],
    placement: {
      mirrorWidth: null,
      mirrorHeight: null,
      offset: { x: 0, y: 0 },
    },
  };
}

export function fakeAdapter(current: JobProgress | null = null) {
  let emit: (progress: JobProgress) => void = () => {};
  const adapter = {
    pickFile: vi.fn(async (_profile: MachineProfile | null): Promise<PickedFile | null> => ({
      name: "sample-job.gc",
      preflight: {
        checks: [
          {
            id: "machineReady",
            level: "pass",
            title: "Machine idle",
            detail: null,
          },
        ],
      },
      frameRefusal: null,
    })),
    runFile: vi.fn(
      async (_profile: MachineProfile | null, _acknowledged: PreflightCheckId[]) => "sample-job.gc",
    ),
    preflight: vi.fn(async (_job: unknown): Promise<Preflight> => ({
      checks: [
        {
          id: "machineReady",
          level: "pass",
          title: "Machine idle",
          detail: null,
        },
      ],
    })),
    runDocument: vi.fn(async (job: { name: string }) => squarePlan(job.name)),
    frame: vi.fn(async (_request: FrameRequest) => "Frame"),
    frameFile: vi.fn(async (_profile: MachineProfile | null, _shape: FrameShape) => "Frame"),
    current: vi.fn(async () => current),
    pause: vi.fn(async () => {}),
    resume: vi.fn(async () => {}),
    stop: vi.fn(async () => {}),
    stopAndWait: vi.fn(async () => {}),
    setOverride: vi.fn(async (_kind: OverrideKind, _percent: number) => {}),
    onProgress: vi.fn(async (handler: (progress: JobProgress) => void) => {
      emit = handler;
      return () => {};
    }),
  } satisfies JobAdapter;
  return { adapter, emit: (p: JobProgress) => emit(p) };
}
