import assert from "node:assert/strict";
import test from "node:test";
import { buildReleaseConfig } from "./release-config.mjs";

const complete = {
  version: "0.1.43",
  downloads: "owner/downloads",
  publicKey: "public key",
  privateKey: "private key",
  hasToken: true,
};

test("without a downloads repository the installers have no updates", () => {
  const { config, updates } = buildReleaseConfig({ version: "0.1.42" });

  assert.equal(updates, false);
  assert.deepEqual(config.plugins.updater, {
    pubkey: "",
    endpoints: [],
    windows: { installMode: "passive" },
  });
  assert.equal(config.bundle.createUpdaterArtifacts, false);
});

test("updates come from the public downloads", () => {
  const { config, updates } = buildReleaseConfig(complete);

  assert.equal(updates, true);
  assert.equal(config.bundle.createUpdaterArtifacts, true);
  assert.equal(config.plugins.updater.pubkey, "public key");
  assert.deepEqual(config.plugins.updater.endpoints, [
    "https://github.com/owner/downloads/releases/latest/download/latest.json",
  ]);
  assert.doesNotMatch(JSON.stringify(config), /private key/);
});

test("a version that could not be updated is not built", () => {
  for (const [setting, value, name] of [
    ["publicKey", "", /MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY/],
    ["privateKey", "", /TAURI_SIGNING_PRIVATE_KEY/],
    ["hasToken", false, /MOOGLE_WORKSHOP_DOWNLOADS_TOKEN/],
  ]) {
    assert.throws(() => buildReleaseConfig({ ...complete, [setting]: value }), name);
  }
  assert.throws(
    () => buildReleaseConfig({ ...complete, downloads: "https://example.com" }),
    /owner\/name/,
  );
});
