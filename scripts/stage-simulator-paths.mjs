// Where Cargo puts a release binary: under CARGO_TARGET_DIR when it is set
// (relative to the working directory, as Cargo reads it), else target/.
import { resolve } from "node:path";

export function releaseBinary(name, env = process.env, platform = process.platform) {
  const targetDir = env.CARGO_TARGET_DIR || "target";
  return resolve(targetDir, "release", `${name}${platform === "win32" ? ".exe" : ""}`);
}
