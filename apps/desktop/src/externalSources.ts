export type ExternalSourceKind =
  | "git-repository"
  | "legacy-archive"
  | "khmod"
  | "kh3-pak"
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

/** A format hint is not proof that a downloaded file belongs to that game. */
export function gameHintForSource(kind: ExternalSourceKind): string | null {
  const hints: Partial<Record<ExternalSourceKind, string>> = {
    "kh3-pak": "kh3-remind",
    kh1pcpatch: "kh1-final-mix",
    kh2pcpatch: "kh2-final-mix",
    compcpatch: "kh-re-chain-of-memories",
    bbspcpatch: "kh-birth-by-sleep-final-mix",
    dddpcpatch: "kh-dream-drop-distance-hd",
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
    kind: "kh3-pak",
    label: "KINGDOM HEARTS III · Unreal Engine PAK",
    readiness: "adapter-required",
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
