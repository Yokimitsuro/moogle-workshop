import { gameLabels } from "../../shared/gameLabels";
import type { FolderMod, ModSummary, ProductSlot, ProfileSummary } from "../../types";
import { gamesOfMod } from "../mods/gameScope";
import { folderModsGame } from "../profiles/folderMods";

export type SearchTarget =
  | { kind: "game"; gameId: string; productId: ProductSlot["id"] }
  | { kind: "mod"; modId: string; version: string }
  | { kind: "folder-mod"; folder: string }
  | { kind: "profile"; profileId: string; gameId: string | null };
export interface SearchEntry { key: string; title: string; subtitle: string; terms: string; target: SearchTarget }

export function searchTargetKey(target: SearchTarget): string {
  if (target.kind === "game") return JSON.stringify(["game", target.gameId]);
  if (target.kind === "mod") return JSON.stringify(["mod", target.modId, target.version]);
  if (target.kind === "folder-mod") return JSON.stringify(["folder-mod", target.folder]);
  return JSON.stringify(["profile", target.profileId]);
}

const aliases: Record<string, string> = {
  "kh1-final-mix": "KH I KH1 KH 1",
  "kh-re-chain-of-memories": "ReCoM Re:CoM COM",
  "kh2-final-mix": "KH II KH2 KH 2",
  "kh-birth-by-sleep-final-mix": "BBS",
  "kh-dream-drop-distance-hd": "DDD",
  "kh-0.2-birth-by-sleep": "KH02 0.2 BBS",
  "kh3-remind": "KH III KH3 KH 3",
  "kh-melody-of-memory": "MoM KHMOM",
  "kh-358-2-days": "KHDAYS DS",
  "kh-358-2-days-port": "KHDAYS port",
  "kh-coded": "KHCODED port",
};
const normalize = (value: string) => value.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();
const gameTerms = (id: string) => [gameLabels[id] ?? id, id, aliases[id] ?? ""].join(" ");

export function buildSearchIndex(
  products: ProductSlot[], mods: ModSummary[], profiles: ProfileSummary[], folderMods: FolderMod[] = [],
): SearchEntry[] {
  const entries: SearchEntry[] = [];
  function add(title: string, subtitle: string, terms: string, target: SearchTarget) {
    entries.push({ key: searchTargetKey(target), title, subtitle, terms: normalize([title, subtitle, terms].join(" ")), target });
  }
  for (const product of products) for (const gameId of product.games) {
    add(gameLabels[gameId] ?? gameId, product.displayName, gameTerms(gameId), { kind: "game", gameId, productId: product.id });
  }
  for (const mod of mods) {
    const games = gamesOfMod(mod);
    add(mod.name, [...mod.authors, ...games.map((id) => gameLabels[id] ?? id)].join(" · "),
      [mod.id, ...games.map(gameTerms)].join(" "), { kind: "mod", modId: mod.id, version: mod.version });
  }
  for (const mod of folderMods) {
    add(mod.name, [mod.author, gameLabels[folderModsGame]].filter(Boolean).join(" · "),
      [mod.folder, gameTerms(folderModsGame)].join(" "), { kind: "folder-mod", folder: mod.folder });
  }
  for (const profile of profiles) {
    add(profile.name, profile.gameId ? gameLabels[profile.gameId] ?? profile.gameId : profile.edition,
      profile.gameId ? gameTerms(profile.gameId) : "", { kind: "profile", profileId: profile.id, gameId: profile.gameId });
  }
  return entries;
}

export function searchLocal(index: SearchEntry[], query: string) {
  const normalized = normalize(query.slice(0, 256));
  const words = normalized.split(" ").filter(Boolean);
  const matches = index.filter((entry) => words.every((word) => entry.terms.includes(word)));
  const score = (entry: SearchEntry) => normalize(entry.title) === normalized ? 0 : normalize(entry.title).startsWith(normalized) ? 1 : 2;
  matches.sort((a, b) => score(a) - score(b));
  return { total: matches.length, results: matches.slice(0, 50) };
}
