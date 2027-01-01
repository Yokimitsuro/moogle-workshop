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
};

const choices: Record<string, () => string> = {
  "beginner": () => t("Principiante"),
  "standard": () => t("Normal"),
  "final-mix": () => "Final Mix",
  "proud": () => t("Experto"),
  "critical": () => t("Crítico"),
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
  staffs: () => t("Bastones"),
  shields: () => t("Escudos"),
  armor: () => t("Protecciones"),
  accessories: () => t("Accesorios"),
};

const fillings: Record<Filling, () => string> = {
  one: () => t("Uno de cada"),
  many: () => t("99 de cada"),
  most: () => t("Todo al máximo"),
};

const read = (labels: Record<string, () => string>, id: string) => labels[id]?.() ?? id;

export function fieldLabel({ name, label }: SaveField): string {
  if (!name) return read(fields, label);
  return label === "count" ? name : `${name} · ${read(fields, label)}`;
}

export const choiceLabel = (id: string) => read(choices, id);
export const sectionLabel = ({ id, name }: SaveSection) => name ?? read(sections, id);
export const fillingLabel = (filling: Filling) => fillings[filling]();
