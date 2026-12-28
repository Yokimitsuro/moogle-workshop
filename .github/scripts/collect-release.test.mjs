import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { collectRelease } from "./collect-release.mjs";

const built = {
  "windows-x64": ["moogle-workshop-desktop.exe", "bundle/nsis/Moogle Workshop_0.1.9_x64-setup.exe"],
  "linux-x64": ["Moogle Workshop_0.1.9_amd64.AppImage"],
  "macos-arm64": ["dmg/Moogle Workshop_0.1.9_aarch64.dmg", "macos/Moogle Workshop.app.tar.gz"],
  "macos-x64": ["dmg/Moogle Workshop_0.1.9_x64.dmg", "macos/Moogle Workshop.app.tar.gz"],
};

async function withRelease(run) {
  const folder = await mkdtemp(join(tmpdir(), "moogle-release-"));
  const source = join(folder, "built");
  const result = join(folder, "result");
  try {
    for (const [system, files] of Object.entries(built)) {
      for (const file of files) {
        await mkdir(join(source, system, file, ".."), { recursive: true });
        await writeFile(join(source, system, file), `${system} ${file}`);
        await writeFile(join(source, system, `${file}.sig`), `signature of ${system}\n`);
      }
    }
    const collect = (updates) =>
      collectRelease({ source, result, version: "0.1.9", address: "https://example.com/v0.1.9", updates });
    await run({ source, result, collect });
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

test("every system is told about its own file", () =>
  withRelease(async ({ result, collect }) => {
    await collect(true);
    const latest = JSON.parse(await readFile(join(result, "latest.json"), "utf8"));
    assert.equal(latest.version, "0.1.9");
    assert.deepEqual(latest.platforms["windows-x86_64"], {
      signature: "signature of windows-x64",
      url: "https://example.com/v0.1.9/Moogle-Workshop-0.1.9-windows-setup.exe",
    });
    assert.deepEqual(Object.keys(latest.platforms).sort(), [
      "darwin-aarch64", "darwin-x86_64", "linux-x86_64", "windows-x86_64",
    ]);
    const files = await readdir(result);
    for (const { signature, url } of Object.values(latest.platforms)) {
      assert.ok(signature);
      assert.ok(files.includes(url.split("/").at(-1)));
    }
    assert.equal(files.length, 8);
    assert.ok(files.includes("moogle-workshop-desktop.exe"));
  }));

test("without updates there is nothing to announce", () =>
  withRelease(async ({ source, result, collect }) => {
    await rm(join(source, "macos-arm64", "macos"), { recursive: true });
    await rm(join(source, "macos-x64", "macos"), { recursive: true });
    await collect(false);
    const files = await readdir(result);
    assert.equal(files.length, 5);
    assert.ok(!files.includes("latest.json"));
  }));

test("a version with a missing package or signature stops", () =>
  withRelease(async ({ source, collect }) => {
    await rm(join(source, "linux-x64", "Moogle Workshop_0.1.9_amd64.AppImage.sig"));
    await assert.rejects(collect(true), /linux-x64/);
    await rm(join(source, "windows-x64", "bundle"), { recursive: true });
    await assert.rejects(collect(false), /setup\.exe in windows-x64/);
  }));
