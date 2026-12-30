// `npm run dev`: Tauri reloads the interface, this reloads the service.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, watch } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "../..");
const CRATES = ["daemon", "device", "core", "ipc", "protocol"];
const cli = join(
  root,
  "target/debug",
  process.platform === "win32" ? "asetek-companion.exe" : "asetek-companion",
);

const run = (program, args, stdio = "inherit") =>
  new Promise((resolve) => {
    spawn(program, args, { cwd: root, stdio })
      .on("error", (error) => {
        console.error(`${program}: ${error.message}`);
        resolve(false);
      })
      .on("exit", (code) => resolve(code === 0));
  });

async function reloadService() {
  // Windows locks running programs.
  if (process.platform === "win32" && existsSync(cli)) await run(cli, ["stop"], "ignore");
  const built = await run("cargo", ["build", "-p", "asetek-companiond", "-p", "asetek-companion"]);
  // Any request of the command line replaces an older service.
  if (built) await run(cli, ["status"], "ignore");
  return built;
}

let queue = Promise.resolve();
const reload = () => {
  queue = queue.then(reloadService);
};

const tauri = join(import.meta.dirname, "node_modules/@tauri-apps/cli/tauri.js");
if (!existsSync(tauri)) {
  const npm = process.platform === "win32" ? "npm.cmd" : "npm";
  const install = spawnSync(npm, ["ci"], {
    cwd: import.meta.dirname,
    stdio: "inherit",
    shell: process.platform === "win32",
  });
  if (install.status !== 0) process.exit(1);
}
if (!(await reloadService())) process.exit(1);

let timer;
for (const crate of CRATES) {
  watch(join(root, "crates", crate), { recursive: true }, (_, file) => {
    if (!/\.(rs|toml|rgba)$/.test(file ?? "")) return;
    clearTimeout(timer);
    timer = setTimeout(reload, 200);
  });
}

const app = spawn(process.execPath, [tauri, "dev", "--config", "tauri.dev.json"], {
  cwd: import.meta.dirname,
  stdio: "inherit",
});
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => app.kill(signal));
app.on("exit", (code) => process.exit(code ?? 0));
