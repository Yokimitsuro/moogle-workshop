import { Gamepad2 } from "lucide-react";
import type { ReactNode } from "react";
import { t } from "../i18n";

export function Topbar({ controllerConnected, children }: {
  controllerConnected: boolean;
  children: ReactNode;
}) {
  return (
    <header className="topbar">
      {children}
      <span aria-live="polite">
        {controllerConnected && <span className="controller-badge">
          <Gamepad2 size={16} />
          {t("Mando conectado")}
        </span>}
      </span>
    </header>
  );
}
