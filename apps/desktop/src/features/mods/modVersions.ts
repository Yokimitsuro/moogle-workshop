import { t } from "../../i18n";
import { errorText, explainError } from "../../shared/nativeErrors";
import type { LibraryState, ModSummary, NewModVersions, OutdatedMod } from "../../types";
import { isImportCancelled } from "../sources/importOperation";

export function isSameVersion(left: OutdatedMod, right: OutdatedMod): boolean {
  return left.id === right.id && left.version === right.version;
}

/** What to say after looking for new versions. */
export function checkResult({ outdated, unanswered }: NewModVersions): string {
  const found = outdated.length
    ? t("Mods con una versión nueva: {count}.", { count: outdated.length })
    : t("No hay versiones nuevas de tus mods.");
  if (!unanswered) return found;
  const missing = t("Mods que no se han podido comprobar: {count}. Revisa tu conexión a internet.", { count: unanswered });
  return outdated.length ? `${found} ${missing}` : missing;
}

/** Updates the mods one by one, and returns what went wrong. A mod that fails does not stop the others. */
export async function updateEach(
  mods: ModSummary[],
  update: (mod: ModSummary) => Promise<LibraryState>,
): Promise<string[]> {
  const failures: string[] = [];
  let library = mods;
  for (const mod of mods) {
    // A mod that needs this one may have brought its new version already.
    if (!library.some((current) => isSameVersion(current, mod))) continue;
    try {
      library = (await update(mod)).mods;
    } catch (reason) {
      if (isImportCancelled(reason)) break;
      failures.push(t("No se pudo actualizar {name}: {reason}", {
        name: mod.name, reason: explainError(errorText(reason)),
      }));
    }
  }
  return failures;
}
