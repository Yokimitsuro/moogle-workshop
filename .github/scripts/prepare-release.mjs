import { writeFile } from "node:fs/promises";

const version = process.env.RELEASE_VERSION ?? "";
if (!/^\d+\.\d+\.\d+$/.test(version)) {
  throw new Error(`RELEASE_VERSION must be SemVer, received '${version}'`);
}

const endpoint = process.env.MOOGLE_WORKSHOP_UPDATER_ENDPOINT?.trim() ?? "";
const publicKey = process.env.MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY?.trim() ?? "";
const privateKey = process.env.TAURI_SIGNING_PRIVATE_KEY?.trim() ?? "";
const signedUpdater = Boolean(endpoint && publicKey && privateKey);

if (endpoint && !endpoint.startsWith("https://")) {
  throw new Error("MOOGLE_WORKSHOP_UPDATER_ENDPOINT must use HTTPS");
}

const config = {
  version,
  bundle: {
    active: true,
    targets: "all",
    createUpdaterArtifacts: signedUpdater,
  },
  plugins: signedUpdater
    ? {
        updater: {
          pubkey: publicKey,
          endpoints: [endpoint],
          windows: { installMode: "passive" },
        },
      }
    : {},
};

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
