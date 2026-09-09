import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(scriptDirectory, "../../..");
const tauriCli = require.resolve("@tauri-apps/cli/tauri.js");
const developmentConfig = JSON.stringify({
  build: {
    devUrl: "http://localhost:1420",
  },
});

const child = spawn(
  process.execPath,
  [tauriCli, "dev", "--config", developmentConfig, ...process.argv.slice(2)],
  {
    cwd: path.resolve(scriptDirectory, ".."),
    env: {
      ...process.env,
      CARGO_TARGET_DIR: path.join(repositoryRoot, "target", "tauri-dev"),
    },
    stdio: "inherit",
  },
);

child.on("error", (error) => {
  console.error(`Unable to start Tauri development mode: ${error.message}`);
  process.exitCode = 1;
});

child.on("exit", (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }

  process.exitCode = code ?? 1;
});
