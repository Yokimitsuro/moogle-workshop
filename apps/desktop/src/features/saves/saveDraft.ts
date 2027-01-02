import type { SaveField, SaveSection } from "../../types";

/** What the player typed, by the id of the field. It can be something that is not right yet. */
export type Draft = Record<string, string>;

export function shownValue(field: SaveField, draft: Draft): string {
  return draft[field.id] ?? String(field.value);
}

export function isValid(field: SaveField, text: string): boolean {
  const value = Number(text);
  return /^\d+$/.test(text) && value >= field.min && value <= field.max;
}

/** A field that is as before is not a change. */
export function withValue(field: SaveField, draft: Draft, text: string): Draft {
  const { [field.id]: _, ...others } = draft;
  return text === String(field.value) ? others : { ...others, [field.id]: text };
}

const changedFields = (sections: readonly SaveSection[], draft: Draft) =>
  sections.flatMap(({ fields }) => fields).filter(({ id }) => id in draft);

export function readChanges(sections: readonly SaveSection[], draft: Draft): Record<string, number> {
  return Object.fromEntries(changedFields(sections, draft).map(({ id }) => [id, Number(draft[id])]));
}

/** The first field with something that the game cannot have. */
export function findMistake(sections: readonly SaveSection[], draft: Draft): SaveField | undefined {
  return changedFields(sections, draft).find((field) => !isValid(field, draft[field.id] ?? ""));
}

/** What is still a change when the save is read again. */
export function stillChanged(sections: readonly SaveSection[], draft: Draft): Draft {
  const fields = changedFields(sections, draft).filter((field) => draft[field.id] !== String(field.value));
  return Object.fromEntries(fields.map(({ id }) => [id, draft[id] ?? ""]));
}

/** The groups with things that are only useful once. */
const equipment = ["keyblades", "staffs", "shields", "armor", "accessories", "gears", "abilities", "finishers"];
const supplies = [
  "recovery", "boosts", "materials", "levels", "chips", "spells", "stage-items", "song-materials",
];
const powers = ["magic", "forms", "summons"];

export type Filling = "one" | "many" | "most";

/** What one button can put in a whole section. */
export function fillingOf(section: SaveSection): Filling | null {
  if (equipment.includes(section.id)) return "one";
  if (supplies.includes(section.id)) return "many";
  return powers.includes(section.id) ? "most" : null;
}

export function isItems(section: SaveSection): boolean {
  return [...equipment, ...supplies, "keyblade-versions"].includes(section.id);
}

export function fill(section: SaveSection, draft: Draft): Draft {
  const one = fillingOf(section) === "one";
  return section.fields.reduce((current, field) => {
    const value = one ? Math.max(1, field.min, Number(shownValue(field, current)) || 0) : field.max;
    return withValue(field, current, String(value));
  }, draft);
}
