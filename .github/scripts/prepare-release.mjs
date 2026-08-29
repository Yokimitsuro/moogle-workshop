import { writeFile } from "node:fs/promises";
import { buildReleaseConfig } from "./release-config.mjs";

const version = process.env.RELEASE_VERSION ?? "";
const endpoint = process.env.MOOGLE_WORKSHOP_UPDATER_ENDPOINT?.trim() ?? "";
const publicKey = process.env.MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY?.trim() ?? "";
const privateKey = process.env.TAURI_SIGNING_PRIVATE_KEY?.trim() ?? "";
const { config, signedUpdater } = buildReleaseConfig({
  version,
  endpoint,
  publicKey,
  privateKey,
});

await writeFile(
  new URL("../tauri.release.conf.json", import.meta.url),
  `${JSON.stringify(config, null, 2)}\n`,
  "utf8",
);

console.log(
  signedUpdater
    ? `Prepared signed updater release ${version}`
    : `Prepared unsigned installer release ${version}; updater channel is not configured`,
);
