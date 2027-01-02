import { FileDown, FileUp, FolderOpen, Save, Undo2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { t } from "../../i18n";
import { guideUrl } from "../../shared/guides";
import { explainError } from "../../shared/nativeErrors";
import { PageError } from "../../shared/PageError";
import type { SaveSlot } from "../../types";
import { RefreshButton } from "../catalog/RepositorySearch";
import { CopyDialog } from "./CopyDialog";
import { EditPanel } from "./EditPanel";
import { ImportDialog } from "./ImportDialog";
import { type SaveSource } from "./saveSources";
import { SlotList } from "./SlotList";
import type { SaveEditor } from "./useSaveEditor";

/** What to do with the saves of a console. */
function ConsoleHelp() {
  return <details className="catalog-help">
    <summary>{t("¿Cómo paso una partida a una consola, o de una consola aquí?")}</summary>
    <div>
      <p>{t("Trae al PC el archivo o la carpeta de la partida de tu consola y ábrelo aquí. Después pulsa Copiar en la partida que quieras y elige dónde ponerla.")}</p>
      <p>{t("Guarda antes una vez en ese juego de la consola. En Switch, PS4 y Nintendo DS, la partida que llevas puede ir a un hueco libre; en las demás ocupa el sitio de otra.")}</p>
      <p>{t("Sirven las tarjetas de memoria de PS2 y PCSX2, y las partidas de Switch, PSP, PS3, PS4, Nintendo DS, 3DS y Game Boy Advance. Las de PS3 y PS4 están cifradas: descífralas antes con un programa como Apollo. Con RPCS3 no hace falta.")}</p>
      <p>{t("De una Switch o una Switch 2, abre la copia que hace JKSV, sea una carpeta o un .zip. Los juegos en versión de nube no guardan nada en la consola.")}</p>
      <p>{t("¿Es para otra persona? Pulsa Copiar, Guardar en un archivo y envíaselo. Esa persona pulsa Importar partida.")}</p>
      <p><a href={guideUrl("saves")} target="_blank" rel="noopener noreferrer">{t("Pasos para cada consola")}</a></p>
    </div>
  </details>;
}

/** Whose saves are shown: a game of this computer, or a file that the player opened. */
function SourcePicker({ sources, selected, onSelect }: {
  sources: readonly SaveSource[]; selected: SaveSource; onSelect: (path: string) => void;
}) {
  const groups = [
    { name: t("En este PC"), sources: sources.filter(({ found }) => found) },
    { name: t("Archivos abiertos"), sources: sources.filter(({ found }) => !found) },
  ].filter((group) => group.sources.length > 0);
  return <select aria-label={t("Partidas de")} title={selected.file.path} value={selected.file.path}
    onChange={(event) => onSelect(event.target.value)}>
    {groups.map((group) => <optgroup key={group.name} label={group.name}>
      {group.sources.map(({ file, title }) => <option key={file.path} value={file.path}>
        {title} ({file.slots.length})
      </option>)}
    </optgroup>)}
  </select>;
}

/** Shows the saves, changes them and copies them to another place. */
export function SaveEditorView({ saves }: { saves: SaveEditor }) {
  const [copying, setCopying] = useState<SaveSlot | null>(null);
  const [importing, setImporting] = useState<{ paths: string[]; isNew: boolean } | null>(null);
  const { sources, selected, editing, busy, error, notice, problems } = saves;
  const isEditing = editing !== null;
  const listError = isEditing || copying || importing ? null : error;
  // They are about the games of this computer, not about a file that the player opened.
  const ownProblems = selected && !selected.found ? [] : problems ?? [];
  // The save can be far down the list, and the result is said at the top.
  useEffect(() => {
    document.querySelector(".content")?.scrollTo({ top: 0 });
  }, [isEditing, notice]);
  const openAndSelect = (what: "file" | "folder") => () => void saves.open(what).then((files) => {
    const first = files.find(({ slots }) => slots.length > 0) ?? files.at(0);
    if (first) saves.select(first.path);
  });

  const importSave = () => void saves.open("file").then((files) => {
    const paths = files.map(({ path }) => path);
    const known = new Set(sources.map(({ file }) => file.path));
    if (paths.length > 0) setImporting({ paths, isNew: !paths.some((path) => known.has(path)) });
  });
  function stopImporting() {
    saves.clearError();
    // Its save is already in the game, or the player does not want it.
    if (importing?.isNew) saves.close(importing.paths[0]!);
    setImporting(null);
  }

  if (editing) return <section id="saves">
    <EditPanel editing={editing} busy={busy} error={error} onDraft={saves.setDraft}
      onSave={() => void saves.saveChanges(editing)} onClose={saves.stopEditing} />
  </section>;

  return <section id="saves">
    <div className="section-heading">
      <div>
        <h1>{t("Editor de partidas")}</h1>
        <p>{t("Cambia tus partidas guardadas, o llévalas de un sitio a otro. Antes de cada cambio guardamos una copia.")}</p>
      </div>
      <div className="heading-actions">
        <button type="button" className="primary-button" disabled={busy} onClick={importSave}>
          <FileDown size={16} />{t("Importar partida")}
        </button>
        <RefreshButton searching={busy} onRefresh={() => void saves.look()} />
      </div>
    </div>
    <ConsoleHelp />

    <div className="save-sources">
      {selected && <SourcePicker sources={sources} selected={selected} onSelect={saves.select} />}
      {selected && !selected.found && <button type="button" className="icon-button" title={t("Cerrar")}
        aria-label={t("Cerrar {name}", { name: selected.title })} onClick={() => saves.close(selected.file.path)}>
        <X size={16} />
      </button>}
      {selected?.file.canUndo && <button type="button" className="secondary-button" disabled={busy}
        onClick={() => void saves.undo(selected.file.path)}>
        <Undo2 size={16} />{t("Deshacer el último cambio")}
      </button>}
      <div className="save-open">
        <button type="button" className="secondary-button" disabled={busy} onClick={openAndSelect("file")}>
          <FileUp size={16} />{t("Abrir archivo")}
        </button>
        <button type="button" className="secondary-button" disabled={busy} onClick={openAndSelect("folder")}>
          <FolderOpen size={16} />{t("Abrir carpeta")}
        </button>
      </div>
    </div>

    {listError && <PageError error={listError} />}
    {notice && <p className="operation-notice" role="status">{notice}</p>}
    {ownProblems.map((problem) => <p className="source-hint" key={problem}>{explainError(problem)}</p>)}

    {selected ? <SlotList source={selected} busy={busy} onEdit={(slot) => void saves.edit(selected.file.path, slot)}
      onCopy={(slot) => { saves.clearError(); setCopying(slot); }} /> : problems && <div className="empty-state">
      <Save size={34} aria-hidden="true" />
      <strong>{t("No hemos encontrado partidas")}</strong>
      <p>{t("Cuando guardes en uno de tus juegos saldrá aquí. También puedes abrir las de una consola.")}</p>
    </div>}

    {importing && <ImportDialog paths={importing.paths} saves={saves} onClose={stopImporting} />}
    {copying && selected && <CopyDialog slot={copying} from={selected} saves={saves} onClose={() => {
      saves.clearError();
      setCopying(null);
    }} />}
  </section>;
}
