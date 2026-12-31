import type { ExternalSourceKind } from "../../types";

export interface ExternalSourceReview {
  normalizedUrl: string;
  kind: ExternalSourceKind;
  label: string;
  readiness: "ready" | "translator-required" | "adapter-required";
}

export function isLegacyArchiveKind(kind: ExternalSourceKind | null): boolean {
  return kind === "legacy-archive" || kind === "kh1pcpatch" || kind === "kh2pcpatch" ||
    kind === "compcpatch" || kind === "bbspcpatch" || kind === "dddpcpatch" || kind === "days" ||
    kind === "recoded";
}

/** A format hint is not proof that a downloaded file belongs to that game. */
export function gameHintForSource(kind: ExternalSourceKind): string | null {
  const hints: Partial<Record<ExternalSourceKind, string>> = {
    kh1pcpatch: "kh1-final-mix",
    kh2pcpatch: "kh2-final-mix",
    compcpatch: "kh-re-chain-of-memories",
    bbspcpatch: "kh-birth-by-sleep-final-mix",
    dddpcpatch: "kh-dream-drop-distance-hd",
    days: "kh-358-2-days-port",
    recoded: "kh-recoded",
  };
  return hints[kind] ?? null;
}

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
  ".pak": {
    kind: "unreal-pak",
    label: "Unreal Engine PAK",
    readiness: "ready",
  },
  ".kh1pcpatch": {
    kind: "kh1pcpatch",
    label: "KHPCPatchManager · Kingdom Hearts I",
    readiness: "translator-required",
  },
  ".kh2pcpatch": {
    kind: "kh2pcpatch",
    label: "KHPCPatchManager · Kingdom Hearts II",
    readiness: "translator-required",
  },
  ".compcpatch": {
    kind: "compcpatch",
    label: "KHPCPatchManager · Re:Chain of Memories",
    readiness: "translator-required",
  },
  ".bbspcpatch": {
    kind: "bbspcpatch",
    label: "KHPCPatchManager · Birth by Sleep",
    readiness: "translator-required",
  },
  ".dddpcpatch": {
    kind: "dddpcpatch",
    label: "KHPCPatchManager · Dream Drop Distance",
    readiness: "translator-required",
  },
  ".days": {
    kind: "days",
    label: "Mod de 358/2 Days",
    readiness: "translator-required",
  },
  ".recoded": {
    kind: "recoded",
    label: "Mod de Re:coded",
    readiness: "translator-required",
  },
};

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
          kind: "git-repository",
          label: "Repositorio Git externo",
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
    const finalSegment = url.pathname.split("/").filter(Boolean).at(-1) ?? "";
    if (
      finalSegment &&
      (!finalSegment.includes(".") || finalSegment.toLowerCase().endsWith(".git"))
    ) {
      return {
        normalizedUrl: url.toString(),
        kind: "git-repository",
        label: "Repositorio Git externo",
        readiness: "translator-required",
      };
    }
    throw new Error("La URL debe apuntar a un repositorio Git o archivo compatible");
  }
  const source = sourceExtensions[extension];
  return {
    normalizedUrl: url.toString(),
    kind: source.kind,
    label: source.label,
    readiness: source.readiness,
  };
}

/** The `author/repository` of an address of GitHub. Null when it is something else. */
export function gitHubRepository(text: string): string | null {
  const start = "https://github.com/";
  try {
    const { normalizedUrl } = classifyExternalUrl(text);
    return normalizedUrl.startsWith(start) ? normalizeGitHubRepo(normalizedUrl.slice(start.length)) : null;
  } catch { return null; }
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
