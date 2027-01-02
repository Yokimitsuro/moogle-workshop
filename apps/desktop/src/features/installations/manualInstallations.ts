import { t } from "../../i18n";
import type {
  DiscoveryResponse,
  InstallationCandidate,
  ManualValidationResponse,
  PcProductId,
} from "../../types";
import { sameFolder } from "./products";

export type ManualRoots = Partial<Record<PcProductId, string>>;
const manualRootsStorageKey = "moogle-workshop.manual-roots.v1";

const productIds: readonly PcProductId[] = [
  "kh-1.5-2.5", "kh-2.8", "kh3", "kh-mom", "kh-days-port", "kh-coded-port",
];
const manualStore = "Manual";

export function readManualRoots(raw: string | null): ManualRoots {
  try {
    const value: unknown = JSON.parse(raw ?? "{}");
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    return Object.fromEntries(Object.entries(value).filter(([id, root]) =>
      productIds.some((productId) => productId === id) &&
      typeof root === "string" && root.length > 0 && root.length <= 4096));
  } catch { return {}; }
}

export function loadManualRoots(): ManualRoots {
  try { return readManualRoots(localStorage.getItem(manualRootsStorageKey)); }
  catch { return {}; }
}

/** Remembers one folder per collection; `null` forgets it. */
export function saveManualRoot(productId: PcProductId, root: string | null) {
  const { [productId]: _previous, ...roots } = loadManualRoots();
  try {
    localStorage.setItem(manualRootsStorageKey,
      JSON.stringify(root === null ? roots : { ...roots, [productId]: root }));
  } catch { /* The choice still works for this session if storage is unavailable. */ }
}

export function withManualInstallation(
  data: DiscoveryResponse,
  productId: PcProductId,
  installation: Pick<InstallationCandidate, "root" | "validation"> | null,
): DiscoveryResponse {
  const products = data.products.map((product) => {
    if (product.id !== productId) return product;
    const found = product.installations.filter((candidate) => candidate.store !== manualStore);
    // The one that a store already has is not repeated.
    const isNew = installation && !found.some(({ root }) => sameFolder(root, installation.root));
    const chosen = isNew ? [{
      store: manualStore,
      version: t("Selección local"),
      root: installation.root,
      validation: installation.validation,
    }] : [];
    return { ...product, installations: [...found, ...chosen] };
  });
  return {
    ...data,
    detectedCount: products.filter((product) => product.installations.length > 0).length,
    products,
  };
}

/**
 * Adds the remembered folders to a detection result. Every folder is validated
 * again; one that fails, such as a disconnected drive, stays visible with its
 * reason and is retried on the next detection.
 */
export async function restoreManualInstallations(
  data: DiscoveryResponse,
  roots: ManualRoots,
  validate: (productId: PcProductId, root: string) => Promise<ManualValidationResponse>,
): Promise<DiscoveryResponse> {
  let restored = data;
  for (const productId of productIds) {
    const root = roots[productId];
    if (!root) continue;
    try {
      restored = withManualInstallation(restored, productId, await validate(productId, root));
    } catch (reason) {
      restored = withManualInstallation(restored, productId, {
        root,
        validation: {
          state: "not-validated",
          marker: null,
          issues: [reason instanceof Error ? reason.message : String(reason)],
        },
      });
    }
  }
  return restored;
}
