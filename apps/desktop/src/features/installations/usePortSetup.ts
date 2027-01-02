import { useEffect, useState } from "react";
import { installPort, openPortPage } from "../../api/installations";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { PcProductId, ProductSlot } from "../../types";
import { isImportCancelled, type ImportOperationRunner } from "../sources/importOperation";

/** Gets the games that are not in the stores: with their installer, or from their page. */
export function usePortSetup({ products, run, refresh, isChoosing, setError }: {
  products: ProductSlot[];
  run: ImportOperationRunner;
  refresh: () => Promise<void>;
  /** The player is choosing a folder. What is wrong with it must not disappear. */
  isChoosing: boolean;
  setError: (error: string | null) => void;
}) {
  const [working, setWorking] = useState<PcProductId | null>(null);
  const [opened, setOpened] = useState<PcProductId | null>(null);
  const isWaiting = products.some(({ id, installations }) => id === opened && installations.length === 0);

  // The installer is another program: the game is looked for when the player comes back.
  useEffect(() => {
    if (!isWaiting || isChoosing) return undefined;
    const lookAgain = () => void refresh();
    window.addEventListener("focus", lookAgain);
    return () => window.removeEventListener("focus", lookAgain);
  }, [isWaiting, isChoosing, refresh]);

  async function get({ id, download }: ProductSlot) {
    setError(null);
    setWorking(id);
    try {
      if (download === "setup") {
        await run((operation) => installPort(id, operation), t("Descarga cancelada."));
      } else {
        await openPortPage(id);
      }
      setOpened(id);
    } catch (reason) {
      if (!isImportCancelled(reason)) setError(errorText(reason));
    } finally {
      setWorking(null);
    }
  }

  return { working, opened, get };
}

export type PortSetup = ReturnType<typeof usePortSetup>;
