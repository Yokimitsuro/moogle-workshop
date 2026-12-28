import { useCallback, useEffect, useState } from "react";
import {
  chooseInstallationRoot,
  discoverInstallations,
  validateManualInstallation,
} from "../../api/installations";
import { errorText } from "../../shared/nativeErrors";
import type { DiscoveryResponse, ProductSlot } from "../../types";
import { loadArtwork } from "../themes/themeArt";
import {
  loadManualRoots,
  restoreManualInstallations,
  saveManualRoot,
  withManualInstallation,
} from "./manualInstallations";

/** The installed games: found in the stores, or in folders chosen by hand. */
export function useInstallations(setError: (error: string | null) => void) {
  const [data, setData] = useState<DiscoveryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyProduct, setBusyProduct] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await restoreManualInstallations(
        await discoverInstallations(), loadManualRoots(), validateManualInstallation));
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setLoading(false);
    }
  }, [setError]);

  // Stored pictures first; missing ones are looked for once the games are known.
  useEffect(() => { void loadArtwork(null); }, []);
  useEffect(() => {
    if (data) void loadArtwork(data.products.flatMap((product) => product.installations.map(({ root }) => root)));
  }, [data]);
  useEffect(() => { void refresh(); }, [refresh]);

  async function chooseFolder(product: ProductSlot) {
    setBusyProduct(product.id);
    setError(null);
    try {
      const root = await chooseInstallationRoot();
      if (!root) {
        return;
      }
      const result = await validateManualInstallation(product.id, root);
      // A wrong folder is shown with its problem but never replaces a remembered one.
      if (result.validation.state === "validated") saveManualRoot(product.id, result.root);
      setData((current) => current && withManualInstallation(current, product.id, result));
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusyProduct(null);
    }
  }

  function forgetFolder(product: ProductSlot) {
    saveManualRoot(product.id, null);
    setData((current) => current && withManualInstallation(current, product.id, null));
  }

  return {
    products: data?.products ?? [],
    warnings: data?.warnings ?? [],
    /** Detection has answered at least once. */
    known: data !== null,
    loading,
    busyProduct,
    refresh,
    chooseFolder,
    forgetFolder,
  };
}

export type Installations = ReturnType<typeof useInstallations>;
