import type { ConnectionState } from "#lib/bindings/ConnectionState.js";
import type { MachineStatus } from "#lib/bindings/MachineStatus.js";
import type { Position } from "#lib/bindings/Position.js";
import { stateLabel } from "./status.js";

/**
 * The machine chip on the mode bar and the jog popover it opens
 * (docs/research/workspace-modes.md, "Jogging outside Machine").
 */

/** The chip's status dot: muted (not connected), ok (idle), busy (moving, held), alert. */
export type ChipTone = "muted" | "ok" | "busy" | "alert";

export interface MachineChip {
  label: string;
  tone: ChipTone;
}

/** The chip's text and dot for the connection and the latest status report. */
export function machineChip(
  connection: ConnectionState,
  status: MachineStatus | null | undefined,
): MachineChip {
  if (connection.status === "connecting") return { label: "Connecting…", tone: "muted" };
  if (connection.status !== "connected") return { label: "Not connected", tone: "muted" };
  if (!status) return { label: "Connected", tone: "muted" };
  const label = stateLabel(status.state);
  switch (status.state.name) {
    case "idle":
      return { label, tone: "ok" };
    case "alarm":
    case "door":
      return { label, tone: "alert" };
    case "sleep":
      return { label, tone: "muted" };
    default:
      return { label, tone: "busy" };
  }
}

/** Shown on a jog popover control that waits for the machine. */
export const NOT_READY = "Connect, and wait for the machine to be idle.";

/** What the popover reads from `machineControl`. */
export interface ControlView {
  readonly canJog: boolean;
  readonly idle: boolean;
}

export interface JogPopoverState {
  /** The jog arrows (and step clicks) take presses. */
  jog: boolean;
  /** Go to work origin, Set user origin here and test fire. */
  idle: boolean;
  /** Set user origin here: idle with a known head position. */
  setUserOrigin: boolean;
}

/**
 * Which jog popover controls are enabled. The machine rules are
 * `machineControl`'s, as in `JogPad`: jogging needs `canJog`, the rest `idle`,
 * so everything is off while a job runs or the machine is not connected.
 */
export function jogPopoverState(
  control: ControlView,
  position: Position | null | undefined,
): JogPopoverState {
  return {
    jog: control.canJog,
    idle: control.idle,
    setUserOrigin: control.idle && position != null,
  };
}
