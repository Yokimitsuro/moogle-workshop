import { HardDrive } from "lucide-react";
import { t } from "../../i18n";
import type { ProductSlot, ProfileSummary } from "../../types";
import { checkedInstallations, profileInstallation } from "../installations/products";

/** Which copy of the game a profile plays with. Hidden when there is only one. */
export function InstallationChoice({ product, profile, disabled, onChoose }: {
  product: ProductSlot;
  profile: ProfileSummary;
  disabled: boolean;
  onChoose: (root: string) => void;
}) {
  const installations = checkedInstallations(product);
  const current = profileInstallation(product, profile);
  const isMissing = !current && !!profile.installation;
  if (installations.length < 2 && !isMissing) return null;
  return (
    <div className="profile-installation">
      <strong><HardDrive size={15} aria-hidden="true" /> {t("Jugar con la instalación de")}</strong>
      <div className="game-filter" role="group" aria-label={t("Jugar con la instalación de")}>
        {installations.map((installation) => (
          <button key={installation.root} type="button" disabled={disabled} title={installation.root}
            aria-pressed={installation === current} onClick={() => onChoose(installation.root)}>
            {installation.store}
          </button>
        ))}
      </div>
      {isMissing
        ? <p className="missing">{t("Ya no se encuentra: {folder}", { folder: profile.installation ?? "" })}</p>
        : <p title={current?.root}>{current?.root}</p>}
    </div>
  );
}
