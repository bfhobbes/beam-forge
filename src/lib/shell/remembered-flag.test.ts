import { describe, expect, it } from "vite-plus/test";
import { rememberedFlag } from "./remembered-flag.js";

function memory(initial: Record<string, string> = {}) {
  const values = new Map(Object.entries(initial));
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
    values,
  };
}

describe("rememberedFlag", () => {
  it("reads the default until a value is saved, then the saved value", () => {
    const storage = memory();
    const flag = rememberedFlag("k", true, storage);
    expect(flag.read()).toBe(true);
    flag.save(false);
    expect(storage.values.get("k")).toBe("0");
    expect(rememberedFlag("k", true, storage).read()).toBe(false);
  });

  it("falls back on junk or without storage", () => {
    expect(rememberedFlag("k", false, memory({ k: "yes" })).read()).toBe(false);
    const none = rememberedFlag("k", true, null);
    none.save(false);
    expect(none.read()).toBe(true);
  });
});
