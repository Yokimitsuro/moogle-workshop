import { CircleAlert } from "lucide-react";
import { t } from "../i18n";
import { explainError } from "../shared/nativeErrors";

export function ErrorBanner({ error, onClose }: { error: string; onClose: () => void }) {
  return (
    <div className="error-banner" role="alert">
      <CircleAlert size={19} />
      <span>{explainError(error)}</span>
      <button type="button" onClick={onClose}>
        {t("Cerrar")}
      </button>
    </div>
  );
}
