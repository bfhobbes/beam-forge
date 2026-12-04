// Measures the Tauri (Svelte) simulator and the egui one for the spike (#62):
// release binary size, start-up to first frame, idle CPU and burn view frame
// time with 10k segments. See "Spike results" in docs/research/egui-evaluation.md.
//
// Build first: `npm run tauri -w simulator -- build --no-bundle` (Tauri simulator,
// release, frontend embedded)
// and `cargo build --release -p bf-simulator-egui --bin bf-simulator-egui
// --example stream_job`. Then, from the repo root:
//
//   node simulator-egui/bench/measure.mjs [size|start|idle|frame|memory|all] [tauri|egui|both]
//
// start, idle and frame open windows. The Tauri app's start and frame
// measurements drive its WebView2 over the Chrome DevTools protocol, so they
// run on Windows only; on Linux use the manual steps in the doc.

import { spawn, execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { createServer } from "node:net";
import { resolve } from "node:path";

const windows = process.platform === "win32";
const exe = windows ? ".exe" : "";
const apps = {
  tauri: resolve(`target/release/bf-simulator${exe}`),
  egui: resolve(`target/release/bf-simulator-egui${exe}`),
};
const streamJob = resolve(`target/release/examples/stream_job${exe}`);
// Job lines: 620 trace a little over 10k segments, as bf-sim traces motion in 10 ms
// steps (at least 16 per line here). BF_SIM_JOB_LINES=10000 makes about 160k.
const JOB_LINES = Number(process.env.BF_SIM_JOB_LINES ?? 620);
const SEGMENTS = Math.floor(JOB_LINES * 16);
const DEVTOOLS_PORT = 9333;

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

/** A free TCP port for the simulator's fake USB server. */
function freePort() {
  return new Promise((done) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });
}

/** Starts an app; resolves stdout lines through `lines`. */
function launch(app, env = {}) {
  const child = spawn(apps[app], [], {
    env: { ...process.env, ...env },
    stdio: ["ignore", "pipe", "ignore"],
  });
  const lines = [];
  const waiting = [];
  let buffer = "";
  child.stdout.on("data", (chunk) => {
    buffer += chunk;
    const parts = buffer.split(/\r?\n/);
    buffer = parts.pop();
    for (const line of parts) {
      lines.push(line);
      for (const wait of waiting.slice()) wait(); // a wait removes itself
    }
  });
  const line = (prefix, timeout = 60_000) =>
    new Promise((done, fail) => {
      const timer = setTimeout(() => fail(new Error(`${app}: no ${prefix} line`)), timeout);
      const check = () => {
        const found = lines.find((l) => l.startsWith(prefix));
        if (found) {
          clearTimeout(timer);
          waiting.splice(waiting.indexOf(check), 1);
          done(found);
        }
      };
      waiting.push(check);
      check();
    });
  return { child, line };
}

function stop(child) {
  child.kill();
}

// ---- Chrome DevTools protocol, for the Tauri app's WebView2 ----

async function devtools() {
  for (let attempt = 0; attempt < 300; attempt++) {
    try {
      const targets = await (await fetch(`http://127.0.0.1:${DEVTOOLS_PORT}/json/list`)).json();
      const page = targets.find((t) => t.type === "page" && t.url.includes("localhost"));
      if (page) return connect(page.webSocketDebuggerUrl);
    } catch {
      // Not up yet.
    }
    await sleep(50);
  }
  throw new Error("WebView2 devtools didn't come up");
}

function connect(url) {
  const socket = new WebSocket(url);
  let id = 0;
  const pending = new Map();
  socket.onmessage = (message) => {
    const reply = JSON.parse(message.data);
    pending.get(reply.id)?.(reply);
    pending.delete(reply.id);
  };
  const send = (method, params = {}) =>
    new Promise((done) => {
      pending.set(++id, done);
      socket.send(JSON.stringify({ id, method, params }));
    });
  const evaluate = async (expression) => {
    const reply = await send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (reply.result?.exceptionDetails) throw new Error(JSON.stringify(reply.result));
    return reply.result?.result?.value;
  };
  return new Promise((done) => {
    socket.onopen = () => done({ evaluate, close: () => socket.close() });
  });
}

const devtoolsEnv = {
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${DEVTOOLS_PORT}`,
};

// ---- measurements ----

function size(app) {
  const bytes = statSync(apps[app]).size;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB (${bytes} bytes)`;
}

/** Wall time from spawning the process to its first painted frame, in ms. */
async function startOnce(app) {
  const port = await freePort();
  const spawned = Date.now();
  if (app === "egui") {
    const { child, line } = launch(app, { BF_SIM_PORT: port, BF_SIM_REPORT_FIRST_FRAME: "1" });
    const frame = Number((await line("BF_SIM_FIRST_FRAME")).split(" ")[1]);
    stop(child);
    return frame - spawned;
  }
  const { child } = launch(app, { BF_SIM_PORT: port, ...devtoolsEnv });
  // First contentful paint, on the wall clock. The first page can be
  // replaced while it loads, so retry on a fresh connection.
  let painted;
  for (let attempt = 0; attempt < 10 && !Number.isFinite(painted); attempt++) {
    const page = await devtools();
    painted = await page
      .evaluate(`new Promise((done) => {
    const check = () => {
      const paint = performance.getEntriesByName("first-contentful-paint")[0];
      if (paint) done(performance.timeOrigin + paint.startTime);
      else setTimeout(check, 20);
    };
    check();
  })`)
      .catch(() => undefined);
    page.close();
  }
  stop(child);
  return painted - spawned;
}

async function start(app) {
  const runs = [];
  for (let run = 0; run < 6; run++) {
    runs.push(Math.round(await startOnce(app)));
    await sleep(1500);
  }
  return `first ${runs[0]} ms, then median ${median(runs.slice(1))} ms (runs: ${runs.join(", ")})`;
}

/** CPU seconds used so far by a process and its descendants. */
function cpuSeconds(pid) {
  if (windows) {
    const script = `$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,KernelModeTime,UserModeTime; $all | ConvertTo-Json -Compress`;
    const all = JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", script]));
    const tree = new Set([pid]);
    for (let grew = true; grew;) {
      grew = false;
      for (const p of all) {
        if (tree.has(p.ParentProcessId) && !tree.has(p.ProcessId)) {
          tree.add(p.ProcessId);
          grew = true;
        }
      }
    }
    const ticks = all
      .filter((p) => tree.has(p.ProcessId))
      .reduce((sum, p) => sum + Number(p.KernelModeTime) + Number(p.UserModeTime), 0);
    return { seconds: ticks / 1e7, processes: tree.size };
  }
  // Linux: /proc/<pid>/stat utime + stime (clock ticks) over the process tree.
  const hz = Number(execFileSync("getconf", ["CLK_TCK"], { encoding: "utf8" }));
  const stats = execFileSync("sh", ["-c", "cat /proc/[0-9]*/stat 2>/dev/null"], {
    encoding: "utf8",
  })
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const fields = line.slice(line.lastIndexOf(")") + 2).split(" ");
      return {
        pid: Number(line.split(" ")[0]),
        ppid: Number(fields[1]),
        ticks: Number(fields[11]) + Number(fields[12]),
      };
    });
  const tree = new Set([pid]);
  for (let grew = true; grew;) {
    grew = false;
    for (const p of stats) {
      if (tree.has(p.ppid) && !tree.has(p.pid)) {
        tree.add(p.pid);
        grew = true;
      }
    }
  }
  const ticks = stats.filter((p) => tree.has(p.pid)).reduce((sum, p) => sum + p.ticks, 0);
  return { seconds: ticks / hz, processes: tree.size };
}

/** Average CPU over a minute with the window open, no client and nothing moving. */
async function idle(app) {
  const port = await freePort();
  const { child } = launch(app, { BF_SIM_PORT: port });
  await sleep(10_000);
  const before = cpuSeconds(child.pid);
  const seconds = 60;
  await sleep(seconds * 1000);
  const after = cpuSeconds(child.pid);
  stop(child);
  const percent = ((after.seconds - before.seconds) / seconds) * 100;
  return `${percent.toFixed(2)}% of one core over ${seconds} s (${after.processes} processes)`;
}

function stream(port, lines = JOB_LINES) {
  return execFileSync(streamJob, [`127.0.0.1:${port}`, String(lines)], { encoding: "utf8" }).trim();
}

// Runs in the Tauri window: zooms the burn view by a hair (the view rebakes
// all segments, as when panning), then times the frame that renders it: its
// render callback alone, and the main thread from the frame's start until
// after it paints. Rasterising the canvas happens in WebView2's GPU process
// and isn't counted, as GPU time isn't counted for egui.
const tauriFrameScript = `(async () => {
  const canvas = document.querySelector("canvas");
  const box = canvas.getBoundingClientRect();
  const nativeRaf = window.requestAnimationFrame.bind(window);
  let rendered = null;
  window.requestAnimationFrame = (callback) => nativeRaf((frameStart) => {
    const started = performance.now();
    callback(frameStart);
    rendered?.({ frameStart, render: performance.now() - started });
  });
  const afterPaint = () => new Promise((done) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = () => done(performance.now());
    channel.port2.postMessage(0);
  });
  const frames = [];
  const renders = [];
  for (let i = 0; i < 310; i++) {
    const done = new Promise((resolve) => (rendered = resolve));
    canvas.dispatchEvent(new WheelEvent("wheel", {
      deltaY: i % 2 ? 1 : -1, clientX: box.x + box.width / 2, clientY: box.y + box.height / 2,
      bubbles: true, cancelable: true,
    }));
    const { frameStart, render } = await done;
    rendered = null;
    const end = await afterPaint();
    if (i >= 10) { frames.push(end - frameStart); renders.push(render); }
  }
  window.requestAnimationFrame = nativeRaf;
  const sorted = (a) => [...a].sort((x, y) => x - y);
  const at = (a, q) => sorted(a)[Math.round((a.length - 1) * q)];
  const mean = (a) => a.reduce((s, x) => s + x, 0) / a.length;
  const stats = (a) => \`mean=\${mean(a).toFixed(2)}ms p50=\${at(a, 0.5).toFixed(2)}ms p95=\${at(a, 0.95).toFixed(2)}ms max=\${at(a, 1).toFixed(2)}ms\`;
  const segments = /Bed with ([0-9]+)/.exec(canvas.getAttribute("aria-label"))[1];
  return \`segments=\${segments} moving frame \${stats(frames)}; render callback \${stats(renders)}\`;
})()`;

async function frame(app) {
  const port = await freePort();
  if (app === "egui") {
    const { child, line } = launch(app, {
      BF_SIM_PORT: port,
      BF_SIM_SPEED: "instant",
      BF_SIM_BENCH_SEGMENTS: SEGMENTS,
    });
    await sleep(2000);
    const streamed = stream(port);
    const result = await line("BF_SIM_BENCH", 120_000);
    stop(child);
    return `${result.replace("BF_SIM_BENCH ", "")} (${streamed})`;
  }
  const { child } = launch(app, { BF_SIM_PORT: port, ...devtoolsEnv });
  const page = await devtools();
  await sleep(2000);
  await page.evaluate(
    `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "Instant").click()`,
  );
  await sleep(500);
  const streamed = stream(port);
  // Let the view take every batch and bake them.
  await sleep(3000 + JOB_LINES);
  const result = await page.evaluate(tauriFrameScript);
  page.close();
  stop(child);
  return `${result} (${streamed})`;
}

/** The process and its descendants (WebView2's or WebKitGTK's helpers included). */
function processTree(pid, all, parentOf) {
  const tree = new Set([pid]);
  for (let grew = true; grew;) {
    grew = false;
    for (const p of all) {
      if (tree.has(parentOf(p)) && !tree.has(p.pid)) {
        tree.add(p.pid);
        grew = true;
      }
    }
  }
  return tree;
}

/**
 * Memory of a process tree, in MB. Windows: private bytes (commit charge, what
 * the processes themselves allocated) and working set (resident, counting
 * shared DLL pages once per process, so the sum overstates). Linux: PSS
 * (shared pages split between their users, so it sums fairly) and RSS.
 */
function memory(pid) {
  const mb = (bytes) => bytes / 1024 / 1024;
  if (windows) {
    const script = `Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,PrivatePageCount,WorkingSetSize | ConvertTo-Json -Compress`;
    const all = JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", script])).map(
      (p) => ({ ...p, pid: p.ProcessId }),
    );
    const tree = processTree(pid, all, (p) => p.ParentProcessId);
    const mine = all.filter((p) => tree.has(p.pid));
    return {
      private: mb(mine.reduce((s, p) => s + Number(p.PrivatePageCount), 0)),
      resident: mb(mine.reduce((s, p) => s + Number(p.WorkingSetSize), 0)),
      processes: mine.length,
      labels: ["private", "working set"],
    };
  }
  const all = execFileSync("sh", ["-c", "cat /proc/[0-9]*/stat 2>/dev/null"], { encoding: "utf8" })
    .split("\n")
    .filter(Boolean)
    .map((line) => ({
      pid: Number(line.split(" ")[0]),
      ppid: Number(line.slice(line.lastIndexOf(")") + 2).split(" ")[1]),
    }));
  const tree = processTree(pid, all, (p) => p.ppid);
  let pss = 0;
  let rss = 0;
  for (const id of tree) {
    try {
      const rollup = execFileSync("cat", [`/proc/${id}/smaps_rollup`], { encoding: "utf8" });
      pss += Number(/^Pss:\s+(\d+)/m.exec(rollup)?.[1] ?? 0) * 1024;
      rss += Number(/^Rss:\s+(\d+)/m.exec(rollup)?.[1] ?? 0) * 1024;
    } catch {
      // Exited meanwhile.
    }
  }
  return { private: mb(pss), resident: mb(rss), processes: tree.size, labels: ["PSS", "RSS"] };
}

/**
 * Memory after start-up, then after a 10k-segment job and after about 160k
 * segments (both kept on screen), plus the CPU the tree used while each job
 * streamed at Instant speed.
 */
async function memoryRun(app) {
  const port = await freePort();
  let page;
  const { child } = launch(app, {
    BF_SIM_PORT: port,
    ...(app === "egui" ? { BF_SIM_SPEED: "instant" } : devtoolsEnv),
  });
  if (app === "tauri") {
    page = await devtools();
    await sleep(2000);
    await page.evaluate(
      `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "Instant").click()`,
    );
  }
  const show = (m) =>
    `${m.labels[0]} ${m.private.toFixed(0)} MB, ${m.labels[1]} ${m.resident.toFixed(0)} MB (${m.processes} processes)`;
  const results = [];
  await sleep(10_000);
  results.push(`idle ${show(memory(child.pid))}`);
  for (const [label, lines] of [
    ["10k segments", 620],
    ["160k segments", 9380],
  ]) {
    const before = cpuSeconds(child.pid);
    const started = Date.now();
    stream(port, lines);
    const wall = (Date.now() - started) / 1000;
    const cpu = cpuSeconds(child.pid).seconds - before.seconds;
    // Let the view take the last batches and draw them.
    await sleep(3000 + lines);
    results.push(
      `${label} ${show(memory(child.pid))}; streaming ${wall.toFixed(1)} s at ${((cpu / wall) * 100).toFixed(0)}% of a core`,
    );
  }
  page?.close();
  stop(child);
  return `\n  ${results.join("\n  ")}`;
}

const [what = "all", which = "both"] = process.argv.slice(2);
const chosen = which === "both" ? ["tauri", "egui"] : [which];
const kinds = what === "all" ? ["size", "start", "idle", "frame", "memory"] : [what];
const run = { size, start, idle, frame, memory: memoryRun };
for (const app of chosen) {
  if (!existsSync(apps[app]))
    throw new Error(`Build ${apps[app]} first (see the top of this file).`);
}
if ((kinds.includes("frame") || kinds.includes("memory")) && !existsSync(streamJob))
  throw new Error(`Build ${streamJob} first.`);
for (const kind of kinds) {
  for (const app of chosen) {
    if (app === "tauri" && !windows && (kind === "start" || kind === "frame")) {
      console.log(`${kind} ${app}: manual on Linux, see the doc`);
      continue;
    }
    console.log(`${kind} ${app}: ${await run[kind](app)}`);
  }
}
