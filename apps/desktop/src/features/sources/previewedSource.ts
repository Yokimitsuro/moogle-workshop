import { classifyExternalUrl } from "./externalSources";
import type { SourceState } from "./useSourceImport";

/** Example mods to look at the screen in a browser during development. */
export function previewedSource(name: string | null): Partial<SourceState> | null {
  if (name === "git") {
    const url = "https://example.org/community/sample-mod";
    return { url, review: classifyExternalUrl(url), riskAccepted: true };
  }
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
