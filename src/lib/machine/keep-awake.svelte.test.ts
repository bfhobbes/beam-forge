import { describe, expect, it, vi } from "vite-plus/test";
import { KeepAwake, previewKeepAwake, type KeepAwakeAdapter } from "./keep-awake.svelte.js";

function memoryStorage() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
  };
}

function fakeAdapter() {
  let failed: ((line: string) => void) | null = null;
  const adapter = {
    set: vi.fn<KeepAwakeAdapter["set"]>(async () => {}),
    onFailed: vi.fn<KeepAwakeAdapter["onFailed"]>(async (handler) => {
      failed = handler;
      return () => (failed = null);
    }),
  };
  return { adapter, fail: (line: string) => failed?.(line) };
}

describe("KeepAwake", () => {
  it("defaults to on", () => {
    const keepAwake = new KeepAwake(fakeAdapter().adapter, memoryStorage(), () => {});
    expect(keepAwake.enabled).toBe(true);
    expect(new KeepAwake(previewKeepAwake, undefined, () => {}).enabled).toBe(true);
  });

  it("remembers the setting", async () => {
    const storage = memoryStorage();
    await new KeepAwake(fakeAdapter().adapter, storage, () => {}).set(false);
    expect(new KeepAwake(fakeAdapter().adapter, storage, () => {}).enabled).toBe(false);
    await new KeepAwake(fakeAdapter().adapter, storage, () => {}).set(true);
    expect(new KeepAwake(fakeAdapter().adapter, storage, () => {}).enabled).toBe(true);
  });

  it("sends the setting at startup and on change", async () => {
    const storage = memoryStorage();
    storage.setItem("beam-forge.machine.keep-awake", "false");
    const { adapter } = fakeAdapter();
    const keepAwake = new KeepAwake(adapter, storage, () => {});
    const stop = await keepAwake.start();
    expect(adapter.set.mock.calls).toEqual([[false]]);
    await keepAwake.set(true);
    expect(adapter.set.mock.calls).toEqual([[false], [true]]);
    stop();
  });

  it("logs when the computer couldn't be kept awake, until stopped", async () => {
    const { adapter, fail } = fakeAdapter();
    const log = vi.fn();
    const stop = await new KeepAwake(adapter, memoryStorage(), log).start();
    fail("Couldn't keep the computer awake: no D-Bus session");
    expect(log).toHaveBeenCalledWith("Couldn't keep the computer awake: no D-Bus session", true);
    stop();
    fail("again");
    expect(log).toHaveBeenCalledTimes(1);
  });

  it("logs when the setting couldn't be sent", async () => {
    const { adapter } = fakeAdapter();
    adapter.set.mockRejectedValueOnce(new Error("IPC down"));
    const log = vi.fn();
    await new KeepAwake(adapter, memoryStorage(), log).set(false);
    expect(log).toHaveBeenCalledWith("Couldn't change keeping the computer awake: IPC down", true);
  });
});
