/** Settings of a published version, which looks for its updates in the releases of `repository`. */
export function buildReleaseConfig({ version, repository = "", publicKey = "", privateKey = "" }) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`RELEASE_VERSION must be SemVer, received '${version}'`);
  }
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository)) {
    throw new Error(`The repository must be owner/name, received '${repository}'`);
  }
  // A version without its key could never be updated, so it must not be published.
  const missing = Object.entries({
    MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY: publicKey,
    TAURI_SIGNING_PRIVATE_KEY: privateKey,
  }).flatMap(([name, value]) => (value ? [] : [name]));
  if (missing.length) {
    throw new Error(`Updates need these settings: ${missing.join(", ")}`);
  }

  return {
    version,
    bundle: {
      active: true,
      // One package for each system, and each of them can update itself.
      targets: ["nsis", "appimage", "app", "dmg"],
      createUpdaterArtifacts: true,
    },
    plugins: {
      updater: {
        pubkey: publicKey,
        endpoints: [`https://github.com/${repository}/releases/latest/download/latest.json`],
        windows: { installMode: "passive" },
      },
    },
  };
}
