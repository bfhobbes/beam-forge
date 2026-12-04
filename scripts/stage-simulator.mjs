// Builds the egui simulator (simulator-egui/, binary bf-simulator-egui) in
// release and stages it as Beam Forge's sidecar,
// src-tauri/binaries/bf-simulator-<target-triple>[.exe], for
// `tauri build --config src-tauri/tauri.bundle.conf.json`. The sidecar keeps the
// name bf-simulator, which is what the app looks for next to itself. The Svelte
// simulator (simulator/) is no longer bundled.
import { copyFileSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { releaseBinary } from "./stage-simulator-paths.mjs";

const build = spawnSync(
  "cargo",
  ["build", "--release", "-p", "bf-simulator-egui", "--bin", "bf-simulator-egui"],
  { stdio: "inherit" },
);
if (build.error || build.status !== 0)
  throw new Error(`Simulator build failed (${build.status ?? build.error?.message}).`);

const triple = /^host: (\S+)$/m.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))?.[1];
if (!triple) throw new Error("Couldn't read the target triple from `rustc -vV`.");
const extension = process.platform === "win32" ? ".exe" : "";
const staged = resolve("src-tauri/binaries", `bf-simulator-${triple}${extension}`);
mkdirSync(resolve("src-tauri/binaries"), { recursive: true });
copyFileSync(releaseBinary("bf-simulator-egui", process.env, process.platform), staged);
console.log(`Staged the egui simulator sidecar at ${staged}`);
