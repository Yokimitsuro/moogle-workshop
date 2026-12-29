import { t } from "../../i18n";

/** Turns a mod of a profile on or off. */
export function ModSwitch({ name, enabled, disabled, onToggle }: {
  name: string;
  enabled: boolean;
  disabled: boolean;
  onToggle: () => void;
}) {
  return (
    <button className={"power-button " + (enabled ? "enabled" : "")} type="button" disabled={disabled}
      onClick={onToggle} aria-label={(enabled ? t("Desactivar ") : t("Activar ")) + name}>
      <i aria-hidden="true" />
      {enabled ? t("Activo") : t("Inactivo")}
    </button>
  );
}
