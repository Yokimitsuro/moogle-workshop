import assert from "node:assert/strict";
import test from "node:test";
import { buildReleaseConfig } from "./release-config.mjs";

test("unsigned installers retain a valid updater config", () => {
  const { config, signedUpdater } = buildReleaseConfig({ version: "0.1.42" });

  assert.equal(signedUpdater, false);
  assert.deepEqual(config.plugins.updater, {
    pubkey: "",
    endpoints: [],
    windows: { installMode: "passive" },
  });
  assert.notEqual(config.plugins.updater, null);
  assert.equal(config.bundle.createUpdaterArtifacts, false);
});

test("signed releases include only an HTTPS endpoint", () => {
  const { config, signedUpdater } = buildReleaseConfig({
    version: "0.1.43",
    endpoint: "https://updates.example/latest.json",
    publicKey: "public key",
    privateKey: "private key",
  });

  assert.equal(signedUpdater, true);
  assert.deepEqual(config.plugins.updater.endpoints, [
    "https://updates.example/latest.json",
  ]);
  assert.throws(
    () =>
      buildReleaseConfig({
        version: "0.1.43",
        endpoint: "http://updates.example/latest.json",
      }),
    /must use HTTPS/,
  );
});
