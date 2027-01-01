import { t } from "../../i18n";

/** The name of the profile that is made for a seed. */
export function SeedProfile({ name, disabled, onRename }: {
  name: string;
  disabled: boolean;
  onRename: (name: string) => void;
}) {
  return <div className="seed-profile">
    <label>
      <span className="source-step">{t("Nombre del perfil")}</span>
      <input value={name} maxLength={80} disabled={disabled} aria-invalid={!name.trim()}
        onChange={(event) => onRename(event.target.value)} />
    </label>
    <p>{t("Cada seed tiene su propio perfil, con los mods que necesita ya en orden y sus propias partidas.")}</p>
  </div>;
}
