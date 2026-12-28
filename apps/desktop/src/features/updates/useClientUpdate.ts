import { useEffect, useState } from "react";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import {
  checkForClientUpdate,
  installClientUpdate,
  type ClientUpdateInfo,
  type DownloadProgress,
} from "./updates";

/** Looks for a new version of the application once, when it starts. */
export function useClientUpdate() {
  const [available, setAvailable] = useState<ClientUpdateInfo | null>(null);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [updating, setUpdating] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (
      import.meta.env.DEV &&
      new URLSearchParams(window.location.search).has("preview-update")
    ) {
      setAvailable({
        currentVersion: "0.1.0",
        version: "0.1.42",
        notes: t("Mejoras de compatibilidad, estabilidad y navegación con mando."),
        date: "2026-08-29T00:00:00Z",
      });
      return;
    }

    let cancelled = false;
    void checkForClientUpdate()
      .then((update) => {
        if (!cancelled) setAvailable(update);
      })
      .catch(() => {
        // Development builds may have no update server.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function install() {
    setUpdating(true);
    setError(null);
    try {
      await installClientUpdate(setProgress);
    } catch (reason) {
      setError(errorText(reason));
      setUpdating(false);
    }
  }

  return { available, progress, updating, error, install };
}
