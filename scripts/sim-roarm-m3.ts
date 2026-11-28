// One-shot RoArm-M3 simulation: station, MuJoCo plant and browser viewer.

import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const REPOSITORY_DIRECTORY = resolve(import.meta.dirname, "..");
const PROFILE_PATH = join(
  REPOSITORY_DIRECTORY,
  "examples/mujoco_sim/profiles/roarm-m3.toml",
);
const VIEWER_INDEX = join(REPOSITORY_DIRECTORY, "dist/viewer/index.html");
const VIEWER_URL = "http://127.0.0.1:8793/viewer/";
// The station binds the plant socket before it writes the arm manifest.
const READY_FILE = ".simulator-arms.json";
const SOCKET_WAIT_SECONDS = 120;

// CONSTRAINT: A control socket under the work directory must fit in SUN_LEN
// (about 104 bytes on macOS). os.tmpdir() is long, so use the short /tmp path.
const workDirectory = mkdtempSync("/tmp/rua-sim-roarm-m3-");
const children: ChildProcess[] = [];
let stopping = false;

function start(command: string, arguments_: string[]): ChildProcess {
  const child = spawn(command, arguments_, {
    cwd: REPOSITORY_DIRECTORY,
    detached: true,
    stdio: "inherit",
  });
  children.push(child);
  child.on("exit", (code, signal) => {
    if (stopping) {
      return;
    }
    console.error(
      `Process ${command} stopped unexpectedly (${signal ?? code ?? "unknown"}).`,
    );
    void shutdown(1);
  });
  return child;
}

function signalGroup(child: ChildProcess, signal: NodeJS.Signals): void {
  if (child.pid === undefined) {
    return;
  }
  try {
    process.kill(-child.pid, signal);
  } catch {
    child.kill(signal);
  }
}

async function waitForExit(
  child: ChildProcess,
  timeoutMilliseconds: number,
): Promise<void> {
  if (child.exitCode !== null || child.signalCode !== null) {
    return;
  }
  await new Promise<void>((resolve) => {
    const timer = setTimeout(resolve, timeoutMilliseconds);
    child.once("exit", () => {
      clearTimeout(timer);
      resolve();
    });
  });
}

async function shutdown(code: number): Promise<void> {
  if (stopping) {
    return;
  }
  stopping = true;
  for (const child of children.toReversed()) {
    signalGroup(child, "SIGTERM");
  }
  await Promise.all(children.map((child) => waitForExit(child, 5000)));
  for (const child of children) {
    if (child.exitCode === null && child.signalCode === null) {
      signalGroup(child, "SIGKILL");
    }
  }
  rmSync(workDirectory, { recursive: true, force: true });
  process.exit(code);
}

async function waitForStation(): Promise<void> {
  const readyPath = join(workDirectory, READY_FILE);
  const deadline = Date.now() + SOCKET_WAIT_SECONDS * 1000;
  while (Date.now() < deadline) {
    if (existsSync(readyPath)) {
      return;
    }
    await sleep(100);
  }
  throw new Error(
    `The station did not publish ${readyPath} within ${SOCKET_WAIT_SECONDS} seconds.`,
  );
}

async function main(): Promise<void> {
  if (!existsSync(VIEWER_INDEX)) {
    console.log("Building the viewer once into dist/viewer.");
    execFileSync("pnpm", ["build"], {
      cwd: REPOSITORY_DIRECTORY,
      stdio: "inherit",
    });
  }

  console.log("Preparing RoArm-M3 vendor meshes.");
  execFileSync(
    "uv",
    [
      "run",
      "--project",
      "examples/mujoco_sim",
      "--locked",
      "python",
      "examples/mujoco_sim/fetch_roarm_m3_meshes.py",
    ],
    { cwd: REPOSITORY_DIRECTORY, stdio: "inherit" },
  );

  console.log(`Station work directory: ${workDirectory}`);
  start("uv", [
    "run",
    "cargo",
    "run",
    "--locked",
    "-p",
    "hebbian-rua-server",
    "--",
    "serve",
    "--local-only-no-remote-cameras",
    "--profile",
    PROFILE_PATH,
    "--simulator-connect-seconds",
    String(SOCKET_WAIT_SECONDS),
    "--work-directory",
    workDirectory,
  ]);
  await waitForStation();

  start("uv", [
    "run",
    "--project",
    "examples/mujoco_sim",
    "--locked",
    "python",
    "examples/mujoco_sim/run.py",
    "--socket-directory",
    workDirectory,
  ]);
  start("pnpm", ["start:viewer"]);

  console.log("Station: http://127.0.0.1:8792");
  console.log(`Viewer:  ${VIEWER_URL}`);
  console.log("Press Ctrl-C to stop the station, the plant and the viewer.");

  // The children keep the event loop alive; this promise never settles.
  await new Promise<void>(() => {});
}

process.on("SIGINT", () => void shutdown(0));
process.on("SIGTERM", () => void shutdown(0));

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error);
  void shutdown(1);
});
