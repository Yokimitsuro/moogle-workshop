import { CircleAlert, FolderOpen, Gamepad2, ShieldCheck, X } from "lucide-react";
import { t } from "../../i18n";
import type { InstallationCandidate } from "../../types";

export function InstallationRow({
  installation,
  onForget,
}: {
  installation: InstallationCandidate;
  onForget?: () => void;
}) {
  const valid = installation.validation.state === "validated";
  return (
    <div
      className={
        "installation-row " + (valid ? "validated" : "needs-review")
      }
    >
      <div className="store-icon">
        {installation.store === "Manual" ? (
          <FolderOpen size={17} />
        ) : (
          <Gamepad2 size={17} />
        )}
      </div>
      <div className="installation-copy">
        <div>
          <strong>{installation.store}</strong>
        </div>
        <p title={installation.root}>{installation.root}</p>
        {!valid && installation.validation.issues[0] && (
          <small>{installation.validation.issues[0]}</small>
        )}
      </div>
      <div
        className={"validation-icon " + (valid ? "valid" : "warning")}
      >
        {valid ? <ShieldCheck size={18} /> : <CircleAlert size={18} />}
      </div>
      {onForget && (
        <button type="button" className="forget-installation" onClick={onForget}
          aria-label={t("Olvidar carpeta") + ": " + installation.root} title={t("Olvidar carpeta")}>
          <X size={14} />
        </button>
      )}
    </div>
  );
}
