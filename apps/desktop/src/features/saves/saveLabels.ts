import { t } from "../../i18n";
import type { SaveField, SaveSection } from "../../types";
import type { Filling } from "./saveDraft";

const fields: Record<string, () => string> = {
  "munny": () => "Munny",
  "difficulty": () => t("Dificultad"),
  "level": () => t("Nivel"),
  "experience": () => t("Experiencia"),
  "hp": () => t("Vida máxima"),
  "mp": () => t("Magia máxima"),
  "ap": () => t("Puntos de habilidad"),
  "attack-points": () => t("Puntos de ataque"),
  "dark-points": () => t("Puntos de oscuridad"),
  "strength": () => t("Fuerza"),
  "defense": () => t("Defensa"),
  "ap-boosts": () => t("AP Boost usados"),
  "strength-boosts": () => t("Power Boost usados"),
  "magic-boosts": () => t("Magic Boost usados"),
  "defense-boosts": () => t("Defense Boost usados"),
  "drive": () => t("Barra de fusión"),
  "owned": () => t("Conseguido"),
  "count": () => t("Cantidad"),
  "moogle-points": () => t("Puntos moguri"),
  "cp": () => t("Puntos de cartas"),
  "medals": () => t("Medallas"),
  "arena-level": () => t("Nivel de la Arena"),
  "drop-points": () => t("Puntos de letargo"),
  "moogle-level": () => t("Nivel del moguri"),
  "heart-points": () => t("Puntos corazón"),
};

const choices: Record<string, () => string> = {
  "beginner": () => t("Principiante"),
  "standard": () => t("Normal"),
  "final-mix": () => "Final Mix",
  "proud": () => t("Experto"),
  "critical": () => t("Crítico"),
  // The first version of KH1 has its own ones.
  "normal": () => t("Nivel normal"),
  "expert": () => t("Nivel experto"),
};

const sections: Record<string, () => string> = {
  general: () => t("General"),
  character: () => t("Personaje"),
  magic: () => t("Magia"),
  forms: () => t("Fusiones"),
  summons: () => t("Invocaciones"),
  recovery: () => t("Curación"),
  boosts: () => t("Mejoras"),
  materials: () => t("Materiales"),
  keyblades: () => t("Llaves espada"),
  "keyblade-versions": () => t("Llaves espada"),
  staffs: () => t("Bastones"),
  shields: () => t("Escudos"),
  armor: () => t("Protecciones"),
  accessories: () => t("Accesorios"),
  teams: () => t("Nivel de cada equipo"),
  "stage-items": () => t("Objetos para las canciones"),
  "song-materials": () => t("Materiales para crear canciones"),
  levels: () => t("Nivel, huecos y mochila"),
  spells: () => t("Magia"),
  abilities: () => t("Habilidades"),
  gears: () => t("Armas"),
  chips: () => t("Chips de la matriz"),
  finishers: () => t("Remates"),
};

/** These fields only need their name: the title of their section says the rest. */
const withoutLabel = ["count", "team-level"];

const read = (labels: Record<string, () => string>, id: string) => labels[id]?.() ?? id;

export function fieldLabel({ name, label, max }: SaveField): string {
  if (!name) return read(fields, label);
  return withoutLabel.includes(label) || max === 1 ? name : `${name} · ${read(fields, label)}`;
}

export const choiceLabel = (id: string) => read(choices, id);
export const sectionLabel = ({ id, name }: SaveSection) => name ?? read(sections, id);

/** What the button of a section does. */
export function fillingLabel(filling: Filling, { fields: all }: SaveSection): string {
  if (filling === "one") return t("Uno de cada");
  const limits = new Set(all.map(({ max }) => max));
  const [count] = limits;
  return filling === "many" && count && limits.size === 1 ? t("{count} de cada", { count }) : t("Todo al máximo");
}
