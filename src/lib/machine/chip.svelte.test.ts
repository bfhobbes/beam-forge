import { describe, expect, it, vi } from "vite-plus/test";
import type { ConnectionState } from "#lib/bindings/ConnectionState.js";
import type { MachineProfile } from "#lib/bindings/MachineProfile.js";
import type { MachineState } from "#lib/bindings/MachineState.js";
import type { MachineStatus } from "#lib/bindings/MachineStatus.js";
import type { PortInfo } from "#lib/bindings/PortInfo.js";
import { Lifecycle } from "#lib/desktop/lifecycle.svelte.js";
import { jogPopoverState, machineChip } from "./chip.js";
import { previewControl } from "./control-adapter.js";
import { MachineControl } from "./control.svelte.js";

const port: PortInfo = {
  key: "tcp:127.0.0.1:23232",
  address: { kind: "tcp", host: "127.0.0.1", port: 23232 },
  label: "Simulator (127.0.0.1:23232)",
  description: null,
  vid: null,
  pid: null,
};
const connected: ConnectionState = {
  status: "connected",
  port,
  machine: { firmware: "grbl", name: "Grbl", version: "1.1h", banner: "" },
};
const disconnected: ConnectionState = { status: "disconnected", reason: null };

function status(state: MachineState): MachineStatus {
  return {
    state,
    machinePosition: { x: 0, y: 0, z: 0 },
    workPosition: { x: 12, y: 3, z: 0 },
    workOffset: null,
    feed: 0,
    spindle: 0,
    overrides: null,
    buffer: null,
    pins: {
      limitX: false,
      limitY: false,
      limitZ: false,
      probe: false,
      door: false,
      hold: false,
      softReset: false,
      cycleStart: false,
    },
    accessories: null,
    line: null,
  };
}

describe("machineChip", () => {
  it("is muted and says so when not connected", () => {
    expect(machineChip(disconnected, null)).toEqual({ label: "Not connected", tone: "muted" });
    expect(machineChip({ status: "connecting", port }, null).tone).toBe("muted");
  });

  it("shows the machine state with a dot per state", () => {
    expect(machineChip(connected, status({ name: "idle" }))).toEqual({
      label: "Idle",
      tone: "ok",
    });
    expect(machineChip(connected, status({ name: "run" }))).toEqual({
      label: "Running",
      tone: "busy",
    });
    expect(machineChip(connected, status({ name: "jog" })).tone).toBe("busy");
    expect(machineChip(connected, status({ name: "hold", code: 0 }))).toEqual({
      label: "Hold · ready",
      tone: "busy",
    });
    expect(machineChip(connected, status({ name: "alarm" }))).toEqual({
      label: "Alarm",
      tone: "alert",
    });
    expect(machineChip(connected, status({ name: "door", code: 1 })).tone).toBe("alert");
  });

  it("ignores a stale status once disconnected", () => {
    expect(machineChip(disconnected, status({ name: "idle" })).label).toBe("Not connected");
  });
});

function setup(state: MachineState = { name: "idle" }) {
  const machine = $state({
    connected: true,
    state: connected,
    status: status(state) as MachineStatus | null,
  });
  const job = $state({ active: false });
  const settings = { settings: [], profile: { homing: false } as MachineProfile };
  const control = new MachineControl(
    { ...previewControl, jog: vi.fn(async () => {}) },
    machine,
    job,
    settings,
    new Lifecycle(),
  );
  const popover = () =>
    jogPopoverState(control, machine.connected ? machine.status?.workPosition : null);
  return { machine, job, control, popover };
}

describe("jogPopoverState", () => {
  it("enables everything when connected and idle", () => {
    const { popover } = setup();
    expect(popover()).toMatchObject({
      jog: true,
      idle: true,
      setUserOrigin: true,
    });
  });

  it("follows machineControl: jogging stays on while jogging, the rest waits for idle", () => {
    const { popover, control } = setup({ name: "jog" });
    expect(popover()).toMatchObject({ jog: control.canJog, idle: control.idle });
    expect(popover()).toMatchObject({ jog: true, idle: false, setUserOrigin: false });
  });

  it("disables every control while a job runs", () => {
    const { popover, job } = setup();
    job.active = true;
    expect(popover()).toMatchObject({ jog: false, idle: false, setUserOrigin: false });
  });

  it("disables every control when not connected", () => {
    const { popover, machine } = setup();
    machine.connected = false;
    machine.state = disconnected;
    expect(popover()).toEqual({ jog: false, idle: false, setUserOrigin: false });
  });

  it("needs a head position to set the user origin", () => {
    const { control } = setup();
    expect(jogPopoverState(control, null).setUserOrigin).toBe(false);
  });
});
