import { CircleAlert } from "lucide-react";
import { useEffect, useRef } from "react";
import { t } from "../i18n";
import { explainError } from "../shared/nativeErrors";

export function ErrorBanner({ error, onClose }: { error: string; onClose: () => void }) {
  const banner = useRef<HTMLDivElement>(null);
  // The button that failed can be far below.
  useEffect(() => { banner.current?.scrollIntoView({ block: "center" }); }, [error]);
  return (
    <div className="error-banner" role="alert" ref={banner}>
      <CircleAlert size={19} />
      <span>{explainError(error)}</span>
      <button type="button" onClick={onClose}>
        {t("Cerrar")}
      </button>
    </div>
  );
}
