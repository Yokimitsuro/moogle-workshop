import { useEffect, useState } from "react";
import {
  checkForClientUpdate, getClientVersion, installClientUpdate, updatesAreOff,
  type ClientUpdateInfo, type DownloadProgress,
} from "../../api/clientUpdate";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";

const previewUpdate = () => import.meta.env.DEV && new URLSearchParams(window.location.search).has("preview-update");

/** Looks for a new version of the application when it starts, and when the player asks. */
export function useClientUpdate() {
  const [available, setAvailable] = useState<ClientUpdateInfo | null>(null);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [updating, setUpdating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [currentVersion, setCurrentVersion] = useState("");
  const [checking, setChecking] = useState(false);
  /** What the last check asked by the player found, in words. */
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (previewUpdate()) {
      setAvailable({
        currentVersion: "0.1.0",
        version: "0.1.42",
        notes: t("Mejoras de compatibilidad, estabilidad y navegación con mando."),
        date: "2026-08-29T00:00:00Z",
      });
      return;
    }

    let cancelled = false;
    void getClientVersion().then((version) => { if (!cancelled) setCurrentVersion(version); });
    void checkForClientUpdate()
      .then((update) => { if (!cancelled) setAvailable(update); })
      .catch(() => {
        // Without internet the application works the same.
      });
    return () => { cancelled = true; };
  }, []);

  async function check() {
    setChecking(true);
    setNotice(null);
    try {
      const update = await checkForClientUpdate();
      setAvailable(update);
      if (!update) setNotice(t("Tienes la última versión."));
    } catch (reason) {
      setNotice(updatesAreOff(reason)
        ? t("Esta copia no se actualiza sola. La que se descarga de GitHub sí.")
        : t("No se ha podido comprobar. Revisa tu conexión a internet y prueba otra vez."));
    } finally {
      setChecking(false);
    }
  }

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

  return { available, progress, updating, error, currentVersion, checking, notice, check, install };
}

export type ClientUpdate = ReturnType<typeof useClientUpdate>;
