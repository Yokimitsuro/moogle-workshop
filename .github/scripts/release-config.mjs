/** Settings of a published version. With a public repository for the downloads, updates are on. */
export function buildReleaseConfig({
  version,
  downloads = "",
  publicKey = "",
  privateKey = "",
  hasToken = false,
}) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`RELEASE_VERSION must be SemVer, received '${version}'`);
  }
  if (downloads) {
    if (!/^[\w.-]+\/[\w.-]+$/.test(downloads)) {
      throw new Error(`The downloads repository must be owner/name, received '${downloads}'`);
    }
    // A version without its key could never be updated, so it must not be published.
    const missing = Object.entries({
      MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY: publicKey,
      TAURI_SIGNING_PRIVATE_KEY: privateKey,
      MOOGLE_WORKSHOP_DOWNLOADS_TOKEN: hasToken,
    }).flatMap(([name, value]) => (value ? [] : [name]));
    if (missing.length) {
      throw new Error(`Updates need these settings: ${missing.join(", ")}`);
    }
  }

  const updates = Boolean(downloads);
  return {
    updates,
    config: {
      version,
      bundle: {
        active: true,
        // One package for each system, and each of them can update itself.
        targets: ["nsis", "appimage", "app", "dmg"],
        createUpdaterArtifacts: updates,
      },
      plugins: {
        updater: {
          pubkey: updates ? publicKey : "",
          endpoints: updates
            ? [`https://github.com/${downloads}/releases/latest/download/latest.json`]
            : [],
          windows: { installMode: "passive" },
        },
      },
    },
  };
}
