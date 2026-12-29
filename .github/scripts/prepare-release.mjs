import { writeFile } from "node:fs/promises";
import { buildReleaseConfig } from "./release-config.mjs";

const setting = (name) => process.env[name]?.trim() ?? "";
const version = setting("RELEASE_VERSION");
const config = buildReleaseConfig({
  version,
  repository: setting("GITHUB_REPOSITORY"),
  publicKey: setting("MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY"),
  privateKey: setting("TAURI_SIGNING_PRIVATE_KEY"),
});

await writeFile(
  new URL("../tauri.release.conf.json", import.meta.url),
  `${JSON.stringify(config, null, 2)}\n`,
  "utf8",
);

console.log(`Prepared version ${version}`);
