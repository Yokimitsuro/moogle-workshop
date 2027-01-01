import { t } from "../../i18n";

/** A name for the profile of a seed that no other profile has. */
export function seedName(player: string, used: string[]): string {
  const name = player ? t("Seed de {player}", { player }) : "Seed";
  let result = name;
  for (let number = 2; used.includes(result); number += 1) result = `${name} ${number}`;
  return result;
}
