import { spawn } from "node:child_process";
import { copyFile, mkdir, readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const desktopRoot = path.resolve(scriptDirectory, "..");
const repositoryRoot = path.resolve(desktopRoot, "../..");
const tauriCli = require.resolve("@tauri-apps/cli/tauri.js");
const standaloneTarget = path.join(repositoryRoot, "target", "tauri-standalone");
const executableName =
  process.platform === "win32"
    ? "moogle-workshop-desktop.exe"
    : "moogle-workshop-desktop";
const tauriConfigPath = path.join(desktopRoot, "src-tauri", "tauri.conf.json");
const tauriConfig = JSON.parse(await readFile(tauriConfigPath, "utf8"));

if (tauriConfig.build?.devUrl !== undefined) {
  throw new Error(
    "The standalone Tauri configuration must not contain build.devUrl",
  );
}

if (typeof tauriConfig.build?.frontendDist !== "string") {
  throw new Error(
    "The standalone Tauri configuration must define build.frontendDist",
  );
}

const child = spawn(
  process.execPath,
  [tauriCli, "build", "--debug", "--no-bundle", ...process.argv.slice(2)],
  {
    cwd: desktopRoot,
    env: {
      ...process.env,
      CARGO_TARGET_DIR: standaloneTarget,
    },
    stdio: "inherit",
  },
);

child.on("error", (error) => {
  console.error(`Unable to build the standalone desktop app: ${error.message}`);
  process.exitCode = 1;
});

child.on("exit", async (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }
  if (code !== 0) {
    process.exitCode = code ?? 1;
    return;
  }

  const source = path.join(standaloneTarget, "debug", executableName);
  const destinationDirectory = path.join(repositoryRoot, "target", "debug");
  const destination = path.join(destinationDirectory, executableName);
  try {
    await mkdir(destinationDirectory, { recursive: true });
    await copyFile(source, destination);
    console.log(`Standalone debug executable: ${destination}`);
  } catch (error) {
    console.error(`Unable to publish the standalone debug executable: ${error.message}`);
    process.exitCode = 1;
  }
});
