import { classifyExternalUrl } from "./externalSources";
import type { SourceState } from "./useSourceImport";

function modWithOptions(): Partial<SourceState> {
  const url = "https://github.com/author/voices";
  const option = (id: string, name: string, size: number) => ({ id, name, size, group: null, isOn: false });
  return {
    url,
    review: classifyExternalUrl(url),
    riskAccepted: true,
    games: ["kh-0.2-birth-by-sleep"],
    options: ["ending"],
    repository: {
      token: "example", commit: "0123456789abcdef", title: "Voices", author: "Author",
      description: "The voices and the scenes in another language.", icon: null, previews: [],
      declaredGame: "kh0.2", detectedGame: "kh-0.2-birth-by-sleep", otherGames: [], isCollection: false,
      supportedGames: [], importableGames: [], disabledOptionalAssets: 0, canImport: true,
      downloadSize: 7_500_000_000,
      options: [option("opening", "Opening song", 416_000_000), option("ending", "Ending song", 591_000_000)],
      warnings: [], dependencies: [], files: [], scripts: [], scriptsTruncated: false, seed: null,
    },
  };
}

/** Example mods to look at the screen in a browser during development. */
export function previewedSource(name: string | null): Partial<SourceState> | null {
  if (name === "git") {
    const url = "https://example.org/community/sample-mod";
    return { url, review: classifyExternalUrl(url), riskAccepted: true };
  }
  if (name === "options") return modWithOptions();
  if (name !== "pak") return null;
  const url = "https://mods.example/kh3-community-mod.pak";
  return {
    url,
    review: classifyExternalUrl(url),
    riskAccepted: true,
    download: {
      kind: "unreal-pak",
      state: "imported",
      path: "C:\\Moogle Workshop\\packages\\a84f…9c21.khmod",
      sha256: "a84f5c019ac95d1b1f72cfe428af47ab7bcb9d7ec876b1de74c22f0e9c219c21",
      size: 48_318_464,
      reused: false,
      verified: true,
      importedMod: null,
      importedDependencies: [],
    },
  };
}
