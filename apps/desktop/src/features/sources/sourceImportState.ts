import { isLegacyArchiveKind, type ExternalSourceKind } from "./externalSources";
import type { RepositoryReview } from "../../types";

interface SourceImportInput {
  kind: ExternalSourceKind | null;
  review: Pick<RepositoryReview, "canImport"> | null;
  game: string;
  riskAccepted: boolean;
  downloading: boolean;
  operationActive: boolean;
  imported: boolean;
}

/** Reading a mod found something only the player can settle: its game, or that it cannot be added. */
export function needsDecision(review: Pick<RepositoryReview, "canImport" | "detectedGame">): boolean {
  return !review.canImport || !review.detectedGame;
}

/** A blocked import is not a running job: only real work may show a busy cursor. */
export function sourceImportState(input: SourceImportInput) {
  const repository = input.kind === "git-repository" || isLegacyArchiveKind(input.kind);
  const requiresGame = repository || input.kind === "unreal-pak";
  const unsupported = repository && input.review?.canImport === false;
  const busy = input.downloading;
  const disabled = !input.kind || !input.riskAccepted || busy || input.operationActive ||
    input.imported || unsupported || (requiresGame && (!repository || !!input.review) && !input.game);
  return { disabled, unsupported, busy };
}
