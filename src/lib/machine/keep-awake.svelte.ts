import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { desktop } from "#lib/desktop/platform.js";
import { machineConsole } from "./console.svelte.js";

/** Typed access to `src-tauri/src/machine/keep_awake.rs`. */
export interface KeepAwakeAdapter {
  /** Applies the setting at once, mid-job included. */
  set(enabled: boolean): Promise<void>;
  /** A console line when the lock couldn't be taken; the job runs anyway. */
  onFailed(handler: (line: string) => void): Promise<() => void>;
}

export const desktopKeepAwake: KeepAwakeAdapter = {
  set: (enabled) => invoke<void>("machine_set_keep_awake", { enabled }),
  onFailed: (handler) => listen<string>("machine:keep-awake", (event) => handler(event.payload)),
};

// Browser preview: no-op. It runs no jobs, so there is nothing to keep awake.
export const previewKeepAwake: KeepAwakeAdapter = {
  set: async () => {},
  onFailed: async () => () => {},
};

const ENABLED_KEY = "beam-forge.machine.keep-awake";

type Storage = Pick<globalThis.Storage, "getItem" | "setItem">;

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/**
 * "Keep this computer awake while a job runs": remembered across sessions
 * and sent to the backend, which holds the lock while a job is active.
 */
export class KeepAwake {
  /** On unless turned off. */
  enabled = $state(true);

  readonly #adapter: KeepAwakeAdapter;
  readonly #storage: Storage | undefined;
  readonly #log: (line: string, error: boolean) => void;

  constructor(
    adapter: KeepAwakeAdapter,
    storage: Storage | undefined,
    log: (line: string, error: boolean) => void,
  ) {
    this.#adapter = adapter;
    this.#storage = storage;
    this.#log = log;
    this.enabled = storage?.getItem(ENABLED_KEY) !== "false";
  }

  /** Sends the setting and logs lock failures to the console. Returns the cleanup. */
  async start(): Promise<() => void> {
    const stop = await this.#adapter.onFailed((line) => this.#log(line, true));
    await this.#send();
    return stop;
  }

  async set(enabled: boolean): Promise<void> {
    this.enabled = enabled;
    this.#storage?.setItem(ENABLED_KEY, String(enabled));
    await this.#send();
  }

  async #send(): Promise<void> {
    try {
      await this.#adapter.set(this.enabled);
    } catch (cause) {
      this.#log(`Couldn't change keeping the computer awake: ${message(cause)}`, true);
    }
  }
}

export const keepAwake = new KeepAwake(
  desktop ? desktopKeepAwake : previewKeepAwake,
  globalThis.window?.localStorage,
  (line, error) => machineConsole.note(line, error),
);
