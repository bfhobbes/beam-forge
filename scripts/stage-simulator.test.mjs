import assert from "node:assert/strict";
import { resolve } from "node:path";
import { test } from "node:test";
import { releaseBinary } from "./stage-simulator-paths.mjs";

test("defaults to target/release", () => {
  assert.equal(
    releaseBinary("bf-simulator-egui", {}, "linux"),
    resolve("target/release/bf-simulator-egui"),
  );
});

test("adds .exe on Windows", () => {
  assert.equal(
    releaseBinary("bf-simulator-egui", {}, "win32"),
    resolve("target/release/bf-simulator-egui.exe"),
  );
});

test("honours CARGO_TARGET_DIR, absolute or relative", () => {
  const absolute = resolve("/cargo-targets/branch");
  assert.equal(
    releaseBinary("bf-simulator-egui", { CARGO_TARGET_DIR: absolute }, "linux"),
    resolve(absolute, "release/bf-simulator-egui"),
  );
  assert.equal(
    releaseBinary("bf-simulator-egui", { CARGO_TARGET_DIR: "out" }, "linux"),
    resolve("out/release/bf-simulator-egui"),
  );
});
