import { useId, useState } from "react";
import { t } from "../../i18n";
import { OptionList } from "../../shared/OptionList";
import { changeOption } from "../../shared/optionGroups";
import { transferSize } from "../../shared/transferSize";
import { GroupNotes } from "./GroupNotes";
import { firstOfPart, releaseOptions, type FileUse, type ReleaseDraft, type ReleaseOption } from "./releaseDraft";
import type { ModCreator } from "./useModCreator";

/** Which files of the release are always used, and which ones the player can choose. */
export function ReleaseStep({ creator, release }: { creator: ModCreator; release: ReleaseDraft }) {
  const titles = useId();
  const { working } = creator;
  const options = releaseOptions(release);
  const groups = [...new Set(options.flatMap(({ group }) => group ?? []))];
  const hasOptional = release.files.some(({ name }) => release.uses[name].kind === "optional");
  return (
    <div className="creator-panel">
      <h2>{t("Elige qué es opcional")}</h2>
      <p>{t("Lo opcional lo elige cada jugador al añadir el mod, y solo se descarga lo que marque.")}</p>
      <ul className="creator-options">
        {release.files.map(({ name, size }) => <ReleaseFile key={name} name={name} size={size} use={release.uses[name]}
          first={firstOfPart(release, name)} titles={titles} disabled={working}
          onChange={(change) => creator.setFileUse(name, change)} />)}
      </ul>
      {hasOptional && <GroupNotes id={titles} previewed groups={groups.map((title) => ({
        title, options: options.filter(({ group }) => group === title).map(({ name }) => name),
      }))} />}
      {options.length > 0 && <Preview options={options} />}
    </div>
  );
}

function ReleaseFile({ name, size, use, first, titles, disabled, onChange }: {
  name: string;
  size: number;
  use: FileUse;
  /** Another file of the same part, which already has the group. */
  first: string | null;
  titles: string;
  disabled: boolean;
  onChange: (change: Partial<FileUse>) => void;
}) {
  const kinds: [FileUse["kind"], string][] = [
    ["always", t("Siempre")], ["optional", t("Opcional")], ["unused", t("No usar")],
  ];
  return (
    <li>
      <div className="creator-option-heading">
        <strong>{name} <small>{transferSize(size)}</small></strong>
        <div className="game-filter" role="group" aria-label={name}>
          {kinds.map(([kind, label]) => <button key={kind} type="button" disabled={disabled}
            aria-pressed={use.kind === kind} onClick={() => onChange({ kind })}>{label}</button>)}
        </div>
      </div>
      {use.kind === "optional" && <div className="creator-part">
        <label className="creator-group">
          {t("Nombre que verá el jugador")}
          <input value={use.option} maxLength={60} disabled={disabled} aria-invalid={!use.option.trim()}
            onChange={(event) => onChange({ option: event.target.value })} />
        </label>
        {first ? <p>{t("Has puesto el mismo nombre que en {file}, así que van juntos.", { file: first })}</p>
          : <label className="creator-group">
            {t("Grupo (opcional)")}
            <input value={use.group} maxLength={60} disabled={disabled} list={titles}
              onChange={(event) => onChange({ group: event.target.value })} />
          </label>}
      </div>}
    </li>
  );
}

/** The same question that the player gets when they add the mod. */
function Preview({ options }: { options: ReleaseOption[] }) {
  const [chosen, setChosen] = useState<string[]>([]);
  return <fieldset className="source-options creator-preview">
    <legend>{t("Así lo verá quien añada tu mod")}</legend>
    <OptionList options={options} disabled={false} isOn={({ id }) => chosen.includes(id)}
      detail={({ size }) => <small>{transferSize(size)}</small>}
      onChange={(id, on) => setChosen(changeOption(options, chosen, id, on))} />
  </fieldset>;
}
