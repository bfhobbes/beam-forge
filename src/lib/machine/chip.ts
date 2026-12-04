import type { ConnectionState } from "#lib/bindings/ConnectionState.js";
import type { MachineStatus } from "#lib/bindings/MachineStatus.js";
import type { PortInfo } from "#lib/bindings/PortInfo.js";
import type { Position } from "#lib/bindings/Position.js";
import { PREVIEW_UNAVAILABLE } from "./adapter.js";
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

/** What the popover reads from the machine connection. */
export interface ConnectionView {
  readonly available: boolean;
  readonly connected: boolean;
  readonly state: ConnectionState;
  readonly selectedPort: PortInfo | undefined;
}

export interface JogPopoverState {
  /** The jog arrows (and step clicks) take presses. */
  jog: boolean;
  /** Go to work origin, Set user origin here and test fire. */
  idle: boolean;
  /** Set user origin here: idle with a known head position. */
  setUserOrigin: boolean;
  /** Not connected: the popover offers Connect. */
  showConnect: boolean;
  /** Connect can run; else `connectHint` says why not. */
  canConnect: boolean;
  connectHint: string;
}

/**
 * Which jog popover controls are enabled. The machine rules are
 * `machineControl`'s, as in `JogPad`: jogging needs `canJog`, the rest `idle`,
 * so everything is off while a job runs or the machine is not connected.
 */
export function jogPopoverState(
  control: ControlView,
  connection: ConnectionView,
  position: Position | null | undefined,
): JogPopoverState {
  const showConnect = connection.available && !connection.connected;
  const connecting = connection.state.status === "connecting";
  const connectHint = !connection.available
    ? PREVIEW_UNAVAILABLE
    : connecting
      ? "Connecting…"
      : connection.selectedPort
        ? `Connect to ${connection.selectedPort.label}`
        : "Choose a port in Machine first.";
  return {
    jog: control.canJog,
    idle: control.idle,
    setUserOrigin: control.idle && position != null,
    showConnect,
    canConnect: showConnect && !connecting && connection.selectedPort !== undefined,
    connectHint,
  };
}
