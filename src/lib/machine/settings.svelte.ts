import type { BedSize } from "#lib/bindings/BedSize.js";
import type { ConnectionState } from "#lib/bindings/ConnectionState.js";
import type { MachineProfile } from "#lib/bindings/MachineProfile.js";
import type { MachineSetting } from "#lib/bindings/MachineSetting.js";
import type { MachineSettings } from "#lib/bindings/MachineSettings.js";
import { machineAdapter, type MachineAdapter } from "./adapter.js";
import { settingsAdapter, type SettingsAdapter } from "./settings-adapter.js";

const STORAGE_KEY = "beam-forge.machine-profile";

/** Why the settings can't be read or changed right now. */
export const NOT_CONFIGURABLE =
  "Pause or finish the job, and wait for the machine to be idle, before reading or changing settings.";

/** Why the profile can't be changed: it belongs to the connected machine. */
export const PROFILE_LOCKED = "Disconnect to choose another machine.";

/** GRBL's factory max travel, used until a profile exists. */
export const DEFAULT_BED: BedSize = { width: 200, height: 200 };

type Storage = Pick<globalThis.Storage, "getItem" | "setItem">;

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/**
 * The connected machine's `$` settings and the active machine profile. The
 * profile is the one source for the bed size, power range and speeds that the
 * editor, GCode generator and time estimator use. Connecting reads `$$`, which
 * creates or refreshes that machine's profile on disk.
 */
export class MachineSettingsStore {
  /** The settings table; empty while disconnected. */
  settings = $state.raw<MachineSetting[]>([]);
  profile = $state.raw<MachineProfile | null>(null);
  profiles = $state.raw<MachineProfile[]>([]);
  loading = $state(false);
  /** A machine connected and its settings wait to be read until it is idle. */
  pending = $state(false);
  /** The setting being written, if any. */
  writing = $state<number | null>(null);
  /** The last failed read, write or save, until the next attempt. */
  error = $state("");
  /** The connected machine's port; while set, the profile is that machine's. */
  connectedPort = $state<string | null>(null);

  readonly #adapter: SettingsAdapter;
  readonly #machine: Pick<MachineAdapter, "state" | "onState">;
  readonly #storage: Storage | undefined;
  /** The port whose settings were read, so a repeated state doesn't re-read. */
  #readFor: string | null = null;
  #canConfigure: () => boolean = () => true;

  constructor(
    adapter: SettingsAdapter,
    machine: Pick<MachineAdapter, "state" | "onState">,
    storage?: Storage,
  ) {
    this.#adapter = adapter;
    this.#machine = machine;
    this.#storage = storage;
  }

  /** The `$32` warning: with laser mode off GRBL stops at every move. */
  get laserModeOff(): boolean {
    const row = this.settings.find((setting) => setting.number === 32);
    if (row) return Number(row.value) !== 1;
    return this.profile !== null && !this.profile.laserMode;
  }

  /** Whether the profile is locked to the connected machine's. */
  get locked(): boolean {
    return this.connectedPort !== null;
  }

  get bed(): BedSize {
    return this.profile?.bed ?? DEFAULT_BED;
  }

  /**
   * Whether the controller takes settings reads and writes now: GRBL parses
   * them only at Idle or Alarm, with no job running.
   */
  get configurable(): boolean {
    return this.#canConfigure();
  }

  /**
   * Loads saved profiles and marks the settings {@link pending} whenever a
   * machine connects. `canConfigure` says when the controller takes settings
   * reads and writes; call {@link readPending} whenever it may have changed.
   */
  async start(canConfigure: () => boolean = () => true): Promise<() => void> {
    this.#canConfigure = canConfigure;
    const stop = await this.#machine.onState((state) => void this.#follow(state));
    await this.#loadProfiles();
    await this.#follow(await this.#machine.state());
    return stop;
  }

  /** Reads the settings a connect left pending, once the machine is idle. */
  async readPending(): Promise<void> {
    if (!this.pending || !this.configurable) return;
    this.pending = false;
    await this.read();
  }

  /** Reads `$$` again. */
  async read(): Promise<void> {
    if (!this.configurable) {
      this.error = NOT_CONFIGURABLE;
      return;
    }
    this.loading = true;
    this.error = "";
    try {
      this.#adopt(await this.#adapter.read());
    } catch (cause) {
      this.error = message(cause);
    } finally {
      this.loading = false;
    }
  }

  /** Writes one setting. Returns whether the controller accepted it. */
  async write(number: number, value: string): Promise<boolean> {
    if (!this.configurable) {
      this.error = NOT_CONFIGURABLE;
      return false;
    }
    this.writing = number;
    this.error = "";
    try {
      this.#adopt(await this.#adapter.write(number, value));
      return true;
    } catch (cause) {
      this.error = message(cause);
      return false;
    } finally {
      this.writing = null;
    }
  }

  /** Saves changes to the active profile. Returns whether they were valid. */
  async saveProfile(changes: Partial<MachineProfile>): Promise<boolean> {
    if (!this.profile) return false;
    this.error = "";
    try {
      this.#setProfile(await this.#adapter.saveProfile({ ...this.profile, ...changes }));
      return true;
    } catch (cause) {
      this.error = message(cause);
      return false;
    }
  }

  /**
   * Makes a saved profile the active one. Refused, with {@link PROFILE_LOCKED}
   * as the error, while a machine is connected: its profile is then the one in
   * use. Returns whether the profile changed.
   */
  selectProfile(id: string): boolean {
    if (this.locked) {
      this.error = PROFILE_LOCKED;
      return false;
    }
    const profile = this.profiles.find((candidate) => candidate.id === id);
    if (!profile) return false;
    this.error = "";
    this.#setProfile(profile);
    return true;
  }

  async #follow(state: ConnectionState): Promise<void> {
    if (state.status !== "connected") {
      this.#readFor = null;
      this.connectedPort = null;
      this.pending = false;
      this.settings = [];
      if (this.error === PROFILE_LOCKED) this.error = "";
      return;
    }
    if (this.#readFor === state.port.key) return;
    this.#readFor = state.port.key;
    this.connectedPort = state.port.key;
    // Show the machine's saved profile at once; reading `$$` refreshes it.
    const saved = this.profiles.find((p) => p.portKey === state.port.key);
    if (saved) this.#setProfile(saved);
    this.pending = true;
    await this.readPending();
  }

  async #loadProfiles(): Promise<void> {
    try {
      this.profiles = await this.#adapter.profiles();
    } catch (cause) {
      this.error = message(cause);
      return;
    }
    const remembered = this.#storage?.getItem(STORAGE_KEY);
    const profile = this.profiles.find((p) => p.id === remembered) ?? this.profiles[0];
    if (profile && !this.profile) this.profile = profile;
  }

  #adopt(read: MachineSettings): void {
    this.settings = read.settings;
    this.#setProfile(read.profile);
  }

  #setProfile(profile: MachineProfile): void {
    this.profile = profile;
    const others = this.profiles.filter((p) => p.id !== profile.id);
    this.profiles = [...others, profile].sort((a, b) => a.name.localeCompare(b.name));
    this.#storage?.setItem(STORAGE_KEY, profile.id);
  }
}

export const machineSettings = new MachineSettingsStore(
  settingsAdapter,
  machineAdapter,
  globalThis.window?.localStorage,
);
