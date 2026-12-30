import { t } from "../../../i18n";
import type { PatchOperationPreview } from "../../../types";

/** No default case: an action without a label must fail type checking, never read as a deletion. */
export function actionLabel(action: PatchOperationPreview["action"]): string {
  switch (action) {
    case "replace": return t("Reemplazar");
    case "add": return t("Añadir");
    case "remove": return t("Eliminar");
    case "copy_original": return t("Copiar original");
    case "list_patch": return t("Combinar tabla");
    case "transform": return t("Transformar");
  }
}
