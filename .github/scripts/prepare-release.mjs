import { writeFile } from "node:fs/promises";
import { buildReleaseConfig } from "./release-config.mjs";

const setting = (name) => process.env[name]?.trim() ?? "";
const version = setting("RELEASE_VERSION");
const { config, updates } = buildReleaseConfig({
  version,
  downloads: setting("MOOGLE_WORKSHOP_DOWNLOADS"),
  publicKey: setting("MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY"),
  privateKey: setting("TAURI_SIGNING_PRIVATE_KEY"),
  hasToken: setting("HAS_DOWNLOADS_TOKEN") === "true",
});

await writeFile(
  new URL("../tauri.release.conf.json", import.meta.url),
  `${JSON.stringify(config, null, 2)}\n`,
  "utf8",
);

console.log(`Prepared version ${version} ${updates ? "with" : "without"} updates`);
