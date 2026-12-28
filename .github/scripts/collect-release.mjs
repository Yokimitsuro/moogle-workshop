/**
 * Gathers the packages of every system in one folder, with clear names, and writes the
 * `latest.json` that tells the installed applications about the new version.
 *
 * node collect-release.mjs <folder with one folder for each system> <result>
 */
import { copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";

/** `update` is the file that an installed application downloads. An `extra` one is only for that. */
const systems = [
  {
    folder: "windows-x64",
    platform: "windows-x86_64",
    files: [
      { end: "-setup.exe", name: (v) => `Moogle-Workshop-${v}-windows-setup.exe`, update: true },
      // Updates look for this exact name, so it has no version.
      { end: "moogle-workshop-desktop.exe", name: () => "moogle-workshop-desktop.exe" },
    ],
  },
  {
    folder: "linux-x64",
    platform: "linux-x86_64",
    files: [{ end: ".AppImage", name: (v) => `Moogle-Workshop-${v}-linux.AppImage`, update: true }],
  },
  ...[
    ["macos-arm64", "darwin-aarch64"],
    ["macos-x64", "darwin-x86_64"],
  ].map(([folder, platform]) => ({
    folder,
    platform,
    files: [
      { end: ".dmg", name: (v) => `Moogle-Workshop-${v}-${folder}.dmg` },
      { end: ".app.tar.gz", name: (v) => `Moogle-Workshop-${v}-${folder}.app.tar.gz`, update: true, extra: true },
    ],
  })),
];

async function only(files, end, folder) {
  const found = files.filter((file) => file.endsWith(end));
  if (found.length !== 1) {
    throw new Error(`Expected one *${end} in ${folder}, found ${found.length}`);
  }
  return found[0];
}

export async function collectRelease({ source, result, version, address, updates }) {
  await mkdir(result, { recursive: true });
  const platforms = {};
  for (const system of systems) {
    const entries = await readdir(join(source, system.folder), { recursive: true, withFileTypes: true });
    const files = entries.filter((entry) => entry.isFile()).map((entry) => join(entry.parentPath, entry.name));
    for (const { end, name, update, extra } of system.files) {
      if (extra && !updates) continue;
      const file = await only(files, end, system.folder);
      await copyFile(file, join(result, name(version)));
      if (update && updates) {
        const signature = await readFile(await only(files, `${basename(file)}.sig`, system.folder), "utf8");
        platforms[system.platform] = { signature: signature.trim(), url: `${address}/${name(version)}` };
      }
    }
  }
  if (updates) {
    const latest = { version, pub_date: new Date().toISOString(), platforms };
    await writeFile(join(result, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`, "utf8");
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [source, result] = process.argv.slice(2);
  const { RELEASE_VERSION: version, DOWNLOADS: downloads, UPDATES: updates } = process.env;
  await collectRelease({
    source,
    result,
    version,
    address: `https://github.com/${downloads}/releases/download/v${version}`,
    updates: updates === "true",
  });
  console.log((await readdir(result)).sort().join("\n"));
}
