import { ArrowLeft, Save, Search } from "lucide-react";
import { useState } from "react";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { SaveField, SaveSection, SaveSlot } from "../../types";
import { LeaveQuestion } from "./LeaveQuestion";
import { fill, fillingOf, findMistake, isItems, isValid, shownValue, withValue, type Draft } from "./saveDraft";
import { choiceLabel, fieldLabel, fillingLabel, sectionLabel } from "./saveLabels";
import { slotDetails, slotTitle } from "./saveSources";
import type { Editing } from "./useSaveEditor";

/** Some things are being used in the game, so there cannot be less. */
function limits({ label, min, max }: SaveField): string {
  return label === "count" && min > 0
    ? t("De {min} a {max}. En uso: {min}", { min, max })
    : t("De {min} a {max}", { min, max });
}

function Field({ field, draft, onDraft }: { field: SaveField; draft: Draft; onDraft: (draft: Draft) => void }) {
  const text = shownValue(field, draft);
  const change = (value: string) => onDraft(withValue(field, draft, value));
  const label = fieldLabel(field);
  const className = field.id in draft ? "changed" : undefined;
  if (field.choices.length > 0) return <label className={className}>
    <span>{label}</span>
    <select value={text} onChange={(event) => change(event.target.value)}>
      {/* The save can have one that nobody knows. */}
      {!field.choices.some(({ value }) => String(value) === text) && <option value={text}>{text}</option>}
      {field.choices.map((choice) => <option key={choice.value} value={choice.value}>{choiceLabel(choice.label)}</option>)}
    </select>
  </label>;
  if (field.max === 1) return <label className={className}>
    <span>{label}</span>
    <input type="checkbox" checked={text === "1"} disabled={field.min === 1} onChange={(event) => change(event.target.checked ? "1" : "0")} />
  </label>;
  const isWrong = field.id in draft && !isValid(field, text);
  return <label className={className}>
    <span>{label}{isWrong && <small role="alert">{limits(field)}</small>}</span>
    <input type="number" min={field.min} max={field.max} step={1} value={text} aria-invalid={isWrong}
      // The wheel moves the page. It must not change a number.
      onWheel={(event) => event.currentTarget.blur()}
      onChange={(event) => change(event.target.value)} />
  </label>;
}

/** What is missing before the changes can be saved. */
function pendingText(count: number, mistake: SaveField | undefined): string {
  if (mistake) return t("Revisa {name}: {limits}", { name: fieldLabel(mistake), limits: limits(mistake) });
  return count === 0 ? t("Sin cambios") : t("Cambios sin guardar: {count}", { count });
}

function Section({ section, draft, isOpen, onDraft }: {
  section: SaveSection; draft: Draft; isOpen: boolean; onDraft: (draft: Draft) => void;
}) {
  const filling = fillingOf(section);
  const isMagic = section.fields.some((field) => field.label === "level" && field.min === 0);
  return <details className="save-section" open={isOpen}>
    <summary>{sectionLabel(section)}</summary>
    {(filling || isMagic) && <div className="save-section-tools">
      {isMagic && <p>{t("0 es sin aprender.")}</p>}
      {filling && <button type="button" className="secondary-button" onClick={() => onDraft(fill(section, draft))}>
        {fillingLabel(filling, section)}
      </button>}
    </div>}
    <div className="save-fields">
      {section.fields.map((field) => <Field key={field.id} field={field} draft={draft} onDraft={onDraft} />)}
    </div>
  </details>;
}

/** Only the items with the text of the search. */
function search(sections: SaveSection[], text: string): SaveSection[] {
  const words = text.trim().toLowerCase();
  if (!words) return sections;
  return sections
    .map((section) => ({ ...section, fields: section.fields.filter(({ name }) => name?.toLowerCase().includes(words)) }))
    .filter(({ fields }) => fields.length > 0);
}

/** In these games the level is not a number of the save. */
function levelHelp(kind: SaveSlot["kind"]): string | null {
  if (kind === "days") return t("Tu nivel depende de los paneles Level Up que coloques en el juego.");
  if (kind === "recoded") return t("Tu nivel depende de los chips Level Up que coloques en el juego.");
  return null;
}

/** Changes one save. Nothing is written until the player says so. */
export function EditPanel({ editing, busy, error, onDraft, onSave, onClose }: {
  editing: Editing;
  busy: boolean;
  error: string | null;
  onDraft: (draft: Draft) => void;
  onSave: () => void;
  onClose: () => void;
}) {
  const [text, setText] = useState("");
  const [isLeaving, setIsLeaving] = useState(false);
  const { slot, sections, draft } = editing;
  const items = sections.filter(isItems);
  const others = sections.filter((section) => !isItems(section));
  const found = search(items, text);
  const count = Object.keys(draft).length;
  const mistake = findMistake(sections, draft);
  // A game with many characters would fill the page.
  const firstCharacter = others.find(({ id }) => id === "character");
  const aboutLevel = levelHelp(slot.kind);

  return <>
    <div className="section-heading">
      <div>
        <h1>{slotTitle(slot)}</h1>
        <p>{slotDetails(slot, true)}</p>
      </div>
      <button type="button" className="secondary-button" disabled={busy}
        onClick={() => count === 0 ? onClose() : setIsLeaving(true)}>
        <ArrowLeft size={16} />{t("Volver a las partidas")}
      </button>
    </div>
    <fieldset className="save-sections" disabled={busy}>
      {others.map((section) => <Section key={section.id + (section.name ?? "")} section={section} draft={draft} onDraft={onDraft}
        isOpen={section.id !== "character" || section === firstCharacter} />)}
    </fieldset>
    {aboutLevel && <p className="source-hint">{aboutLevel}</p>}
    {items.length > 0 && <>
      <h2 className="save-items-title">{t("Objetos")}</h2>
      <label className="search-input-label">
        <Search size={17} aria-hidden="true" />
        <input type="search" value={text} placeholder={t("Buscar un objeto")} aria-label={t("Buscar un objeto")}
          onChange={(event) => setText(event.target.value)} />
      </label>
      <fieldset className="save-sections" disabled={busy}>
        {found.map((section) => <Section key={section.id + String(text.trim() !== "")} section={section} draft={draft} onDraft={onDraft}
          isOpen={text.trim() !== ""} />)}
      </fieldset>
      {found.length === 0 && <p className="source-hint">{t("No hay objetos con ese nombre.")}</p>}
      {slot.kind !== "melody" && <p className="source-hint">
        {t("Los objetos clave no salen, porque cambiarlos podría estropear la historia.")}
      </p>}
    </>}
    <div className="save-bar">
      {error
        ? <p className="source-error" role="alert">{explainError(error)}</p>
        : <p className={mistake && "source-error"}>{pendingText(count, mistake)}</p>}
      <button type="button" className="secondary-button" disabled={busy || count === 0} onClick={() => onDraft({})}>
        {t("Descartar")}
      </button>
      <button type="button" className="primary-button" disabled={busy || count === 0 || !!mistake} onClick={onSave}>
        <Save size={16} />{t("Guardar cambios")}
      </button>
    </div>
    {isLeaving && <LeaveQuestion onStay={() => setIsLeaving(false)} onLeave={onClose} />}
  </>;
}
