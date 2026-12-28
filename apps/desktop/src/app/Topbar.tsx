import { Gamepad2, RefreshCw } from "lucide-react";
import type { ReactNode } from "react";
import { t } from "../i18n";

export function Topbar({ controllerConnected, detecting, onDetect, children }: {
  controllerConnected: boolean;
  detecting: boolean;
  onDetect: () => void;
  children: ReactNode;
}) {
  return (
    <header className="topbar">
      {children}
      <div className="topbar-actions">
        <span aria-live="polite">
          {controllerConnected && <span className="controller-badge">
            <Gamepad2 size={16} />
            {t("Mando conectado")}
          </span>}
        </span>
        <button
          className="icon-button"
          type="button"
          onClick={onDetect}
          disabled={detecting}
          aria-label={t("Volver a detectar instalaciones")}
          title={t("Volver a detectar")}
        >
          <RefreshCw className={detecting ? "spinning" : ""} size={18} />
        </button>
      </div>
    </header>
  );
}
