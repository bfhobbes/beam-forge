import type { LayoutStorage } from "./panel-layout.js";

function browserStorage(): LayoutStorage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null; // Storage can be disabled; the flag then resets each launch.
  }
}

/**
 * A UI preference kept in localStorage as "1" or "0", such as whether a panel
 * section is open. Anything else, or no storage, reads as the default.
 */
export function rememberedFlag(
  key: string,
  fallback: boolean,
  storage: LayoutStorage | null = browserStorage(),
) {
  function read(): boolean {
    try {
      const stored = storage?.getItem(key);
      return stored === "1" ? true : stored === "0" ? false : fallback;
    } catch {
      return fallback;
    }
  }
  function save(value: boolean): void {
    try {
      storage?.setItem(key, value ? "1" : "0");
    } catch {
      // Quota or privacy mode: keep the value for this session only.
    }
  }
  return { read, save };
}
