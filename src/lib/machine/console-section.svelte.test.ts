import { describe, expect, it } from "vite-plus/test";
import { ConsoleSection } from "./console-section.svelte.js";

function memory() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
  };
}

describe("ConsoleSection", () => {
  it("starts collapsed, and remembers being opened or closed", () => {
    const storage = memory();
    const section = new ConsoleSection(storage);
    expect(section.open).toBe(false);
    section.toggle();
    expect(section.open).toBe(true);
    expect(new ConsoleSection(storage).open).toBe(true);
    section.toggle();
    expect(new ConsoleSection(storage).open).toBe(false);
  });

  it("works without storage, or with storage that throws", () => {
    const broken = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
    };
    for (const storage of [undefined, broken]) {
      const section = new ConsoleSection(storage);
      expect(section.open).toBe(false);
      section.toggle();
      expect(section.open).toBe(true);
    }
  });
});
