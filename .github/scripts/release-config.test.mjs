import assert from "node:assert/strict";
import test from "node:test";
import { buildReleaseConfig } from "./release-config.mjs";

const complete = {
  version: "0.1.43",
  repository: "owner/application",
  publicKey: "public key",
  privateKey: "private key",
};

test("updates come from the releases of the same repository", () => {
  const config = buildReleaseConfig(complete);

  assert.equal(config.bundle.createUpdaterArtifacts, true);
  assert.equal(config.plugins.updater.pubkey, "public key");
  assert.deepEqual(config.plugins.updater.endpoints, [
    "https://github.com/owner/application/releases/latest/download/latest.json",
  ]);
  assert.doesNotMatch(JSON.stringify(config), /private key/);
});

test("a version that could not be updated is not built", () => {
  for (const [setting, value, name] of [
    ["publicKey", "", /MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY/],
    ["privateKey", "", /TAURI_SIGNING_PRIVATE_KEY/],
    ["repository", "https://example.com", /owner\/name/],
    ["version", "next", /SemVer/],
  ]) {
    assert.throws(() => buildReleaseConfig({ ...complete, [setting]: value }), name);
  }
});
