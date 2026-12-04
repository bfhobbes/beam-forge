import type { PrefsStorage } from "#lib/canvas/view-prefs.svelte.js";

const OPEN_KEY = "beam-forge:console-open";

/**
 * Whether Machine's console section is open: collapsed by default, and
 * remembered between launches.
 */
export class ConsoleSection {
  open = $state(false);
  #storage: PrefsStorage | undefined;

  constructor(storage?: PrefsStorage) {
    this.#storage = storage;
    try {
      this.open = storage?.getItem(OPEN_KEY) === "true";
    } catch {
      // Disabled storage: start collapsed.
    }
  }

  toggle(): void {
    this.open = !this.open;
    try {
      this.#storage?.setItem(OPEN_KEY, String(this.open));
    } catch {
      // Full or disabled storage only costs remembering the choice.
    }
  }
}

function browserStorage(): PrefsStorage | undefined {
  try {
    return globalThis.window?.localStorage;
  } catch {
    return undefined;
  }
}

export const consoleSection = new ConsoleSection(browserStorage());
