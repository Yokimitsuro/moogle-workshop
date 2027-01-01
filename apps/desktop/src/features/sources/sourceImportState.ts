import type { ExternalSourceKind } from "../../types";
import { isLegacyArchiveKind } from "./externalSources";
import type { RepositoryReview } from "../../types";

interface SourceImportInput {
  kind: ExternalSourceKind | null;
  review: Pick<RepositoryReview, "canImport"> | null;
  games: string[];
  riskAccepted: boolean;
  downloading: boolean;
  operationActive: boolean;
  imported: boolean;
  /** The profile of a seed cannot be left without a name. */
  needsName: boolean;
}

/** A blocked import is not a running job: only real work may show a busy cursor. */
export function sourceImportState(input: SourceImportInput) {
  const repository = input.kind === "git-repository" || isLegacyArchiveKind(input.kind);
  const requiresGame = repository || input.kind === "unreal-pak";
  const unsupported = repository && input.review?.canImport === false;
  const busy = input.downloading;
  const disabled = !input.kind || !input.riskAccepted || busy || input.operationActive ||
    input.imported || input.needsName || unsupported || (requiresGame && (!repository || !!input.review) && input.games.length === 0);
  return { disabled, unsupported, busy };
}
