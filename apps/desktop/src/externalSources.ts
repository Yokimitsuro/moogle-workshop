export const OPENKH_FEED_URL =
  "https://raw.githubusercontent.com/OpenKH/mods-manager-feed/main/downloadable-mods.json";

const MAX_FEED_BYTES = 2 * 1024 * 1024;
const MAX_FEED_ENTRIES = 2_000;

export type OpenKhGameCode = "kh1" | "kh2" | "bbs" | "recom" | "ddd";

export interface ExternalCatalogMod {
  repo: string;
  name: string;
  author: string;
  sourceUrl: string;
  games: OpenKhGameCode[];
}

export type ExternalSourceKind =
  | "github-repository"
  | "khmod"
  | "kh1pcpatch"
  | "kh2pcpatch"
  | "compcpatch"
  | "bbspcpatch"
  | "dddpcpatch";

export interface ExternalSourceReview {
  normalizedUrl: string;
  kind: ExternalSourceKind;
  label: string;
  readiness: "ready" | "translator-required" | "adapter-required";
}

const feedGameAliases: Record<string, OpenKhGameCode | undefined> = {
  kh1: "kh1",
  kh2: "kh2",
  bbs: "bbs",
  recom: "recom",
  com: "recom",
  ddd: "ddd",
  kh3d: "ddd",
};

const sourceExtensions: Record<
  string,
  {
    kind: ExternalSourceKind;
    label: string;
    readiness: ExternalSourceReview["readiness"];
  }
> = {
  ".khmod": {
    kind: "khmod",
    label: "Paquete nativo de Moogle Workshop",
    readiness: "ready",
  },
  ".kh1pcpatch": {
    kind: "kh1pcpatch",
    label: "KHPCPatchManager · Kingdom Hearts I",
    readiness: "adapter-required",
  },
  ".kh2pcpatch": {
    kind: "kh2pcpatch",
    label: "KHPCPatchManager · Kingdom Hearts II",
    readiness: "adapter-required",
  },
  ".compcpatch": {
    kind: "compcpatch",
    label: "KHPCPatchManager · Re:Chain of Memories",
    readiness: "adapter-required",
  },
  ".bbspcpatch": {
    kind: "bbspcpatch",
    label: "KHPCPatchManager · Birth by Sleep",
    readiness: "adapter-required",
  },
  ".dddpcpatch": {
    kind: "dddpcpatch",
    label: "KHPCPatchManager · Dream Drop Distance",
    readiness: "adapter-required",
  },
};

export async function loadOpenKhCatalog(
  signal?: AbortSignal,
): Promise<ExternalCatalogMod[]> {
  const response = await fetch(OPENKH_FEED_URL, {
    headers: { Accept: "application/json" },
    signal,
  });
  if (!response.ok) {
    throw new Error(`El catálogo OpenKH respondió con HTTP ${response.status}`);
  }

  const contentLength = Number(response.headers.get("content-length") ?? "0");
  if (Number.isFinite(contentLength) && contentLength > MAX_FEED_BYTES) {
    throw new Error("El catálogo OpenKH supera el límite de seguridad");
  }
  const text = await response.text();
  if (new TextEncoder().encode(text).byteLength > MAX_FEED_BYTES) {
    throw new Error("El catálogo OpenKH supera el límite de seguridad");
  }

  let input: unknown;
  try {
    input = JSON.parse(text);
  } catch {
    throw new Error("El catálogo OpenKH no contiene JSON válido");
  }
  return parseOpenKhFeed(input);
}

export function parseOpenKhFeed(input: unknown): ExternalCatalogMod[] {
  if (!isRecord(input) || !isRecord(input.mods)) {
    throw new Error("El catálogo OpenKH no tiene la estructura esperada");
  }

  const byRepo = new Map<string, ExternalCatalogMod>();
  let entryCount = 0;
  for (const [feedGame, entries] of Object.entries(input.mods)) {
    const game = feedGameAliases[feedGame.toLowerCase()];
    if (!game || !Array.isArray(entries)) continue;

    for (const entry of entries) {
      entryCount += 1;
      if (entryCount > MAX_FEED_ENTRIES) {
        throw new Error("El catálogo OpenKH contiene demasiadas entradas");
      }
      if (!isRecord(entry) || typeof entry.repo !== "string") continue;
      const repo = normalizeGitHubRepo(entry.repo);
      if (!repo) continue;

      const key = repo.toLowerCase();
      const existing = byRepo.get(key);
      if (existing) {
        if (!existing.games.includes(game)) existing.games.push(game);
        continue;
      }
      const [author, name] = repo.split("/");
      byRepo.set(key, {
        repo,
        name,
        author,
        sourceUrl: `https://github.com/${repo}`,
        games: [game],
      });
    }
  }

  return [...byRepo.values()].sort((left, right) =>
    left.name.localeCompare(right.name, undefined, { sensitivity: "base" }),
  );
}

export function classifyExternalUrl(input: string): ExternalSourceReview {
  const trimmed = input.trim();
  const shorthand = normalizeGitHubRepo(trimmed);
  const value = shorthand ? `https://github.com/${shorthand}` : trimmed;

  let url: URL;
  try {
    url = new URL(value);
  } catch {
    throw new Error("Introduce una URL HTTPS o un repositorio owner/name");
  }
  if (url.protocol !== "https:") {
    throw new Error("Por seguridad solo se admiten URLs HTTPS");
  }
  if (url.username || url.password || isLocalHost(url.hostname)) {
    throw new Error("La URL contiene un destino local o credenciales no permitido");
  }
  url.hash = "";

  if (url.hostname.toLowerCase() === "github.com") {
    const parts = url.pathname.split("/").filter(Boolean);
    if (parts.length === 2) {
      const repo = normalizeGitHubRepo(
        `${parts[0]}/${parts[1].replace(/\.git$/i, "")}`,
      );
      if (repo) {
        return {
          normalizedUrl: `https://github.com/${repo}`,
          kind: "github-repository",
          label: "Repositorio compatible con OpenKH",
          readiness: "translator-required",
        };
      }
    }
  }

  const lowerPath = decodeURIComponent(url.pathname).toLowerCase();
  const extension = Object.keys(sourceExtensions).find((item) =>
    lowerPath.endsWith(item),
  );
  if (!extension) {
    throw new Error(
      "La URL debe apuntar a un .khmod, un repositorio GitHub o un archivo *pcpatch compatible",
    );
  }
  const source = sourceExtensions[extension];
  return {
    normalizedUrl: url.toString(),
    kind: source.kind,
    label: source.label,
    readiness: source.readiness,
  };
}

function normalizeGitHubRepo(value: string): string | null {
  const trimmed = value.trim().replace(/\.git$/i, "");
  const match =
    /^([A-Za-z0-9](?:[A-Za-z0-9-]{0,38}))\/([A-Za-z0-9._-]{1,100})$/.exec(
      trimmed,
    );
  if (!match || match[2] === "." || match[2] === "..") return null;
  return `${match[1]}/${match[2]}`;
}

function isLocalHost(hostname: string): boolean {
  const host = hostname.toLowerCase().replace(/^\[|\]$/g, "");
  return (
    host === "localhost" ||
    host === "::1" ||
    host.endsWith(".localhost") ||
    /^127\./.test(host) ||
    /^10\./.test(host) ||
    /^192\.168\./.test(host) ||
    /^169\.254\./.test(host) ||
    /^172\.(1[6-9]|2\d|3[01])\./.test(host)
  );
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
