export function buildReleaseConfig({
  version,
  endpoint = "",
  publicKey = "",
  privateKey = "",
}) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`RELEASE_VERSION must be SemVer, received '${version}'`);
  }
  if (endpoint && !endpoint.startsWith("https://")) {
    throw new Error("MOOGLE_WORKSHOP_UPDATER_ENDPOINT must use HTTPS");
  }

  const signedUpdater = Boolean(endpoint && publicKey && privateKey);
  return {
    signedUpdater,
    config: {
      version,
      bundle: {
        active: true,
        targets: "all",
        createUpdaterArtifacts: signedUpdater,
      },
      plugins: {
        updater: signedUpdater
          ? {
              pubkey: publicKey,
              endpoints: [endpoint],
              windows: { installMode: "passive" },
            }
          : {
              pubkey: "",
              endpoints: [],
              windows: { installMode: "passive" },
            },
      },
    },
  };
}
