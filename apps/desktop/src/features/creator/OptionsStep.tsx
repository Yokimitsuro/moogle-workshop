import { FolderOpen, FolderSearch, Plus, Trash2, TriangleAlert } from "lucide-react";
import { useId, useState, type ReactNode } from "react";
import { t } from "../../i18n";
import { transferSize } from "../../shared/transferSize";
import type { ModOptionReview } from "../../types";
import { FolderNote, PartNotes } from "./FolderReport";
import { GroupNotes } from "./GroupNotes";
import { optionGroups, repeatedInOptions } from "./modDraft";
import type { ModCreator } from "./useModCreator";

/** The parts of the mod that each player turns on or off. Most mods do not need any. */
export function OptionsStep({ creator, options }: { creator: ModCreator; options: ModOptionReview[] }) {
  const { working, removed, draft: { groups } } = creator;
  const [name, setName] = useState("");
  const titles = useId();
  const grouped = optionGroups(options, groups);
  const search = creator.extraction ? t("Buscar mis cambios") : t("Leer la carpeta");
  return (
    <div className="creator-panel">
      <h2>{t("Añade opciones, si quieres")}</h2>
      <p>{t("Una opción es una parte del mod que cada jugador activa o desactiva en su perfil, como otro color u otras voces. Si no necesitas ninguna, sigue con la ficha.")}</p>
      {options.length > 0 && <>
        <ul className="creator-options">
          {options.map((option) => <Option key={option.name} option={option} working={working}
            onOpen={() => creator.openFolder(option.folder)} onRemove={() => creator.removeOption(option)}>
            <label className="creator-group">
              {t("Grupo (opcional)")}
              <input value={groups[option.name] ?? ""} maxLength={60} disabled={working} list={titles}
                onChange={(event) => creator.choose({ groups: { ...groups, [option.name]: event.target.value } })} />
            </label>
          </Option>)}
        </ul>
        <GroupNotes id={titles} groups={grouped} />
        {repeatedInOptions(options, groups) && <p className="creator-tip">
          <TriangleAlert size={16} aria-hidden="true" />
          {t("Varias opciones cambian el mismo archivo. Si se activan a la vez, se usa la última de la lista. Para que no se pueda, ponles el mismo grupo.")}
        </p>}
        <p>{t("Pon en la carpeta de cada opción sus archivos, colocados igual que los del mod, y pulsa «{button}». Para cambiar su nombre, cambia el de su carpeta.", { button: search })}</p>
      </>}
      {removed && <div className="creator-removed" role="status">
        <p>{t("Hemos quitado «{name}». Sus archivos no se han borrado: están en otra carpeta, por si los quieres.", { name: removed.name })}</p>
        <button className="secondary-button" type="button" onClick={() => creator.openFolder(removed.folder)}>
          <FolderOpen size={16} />
          {t("Abrir carpeta")}
        </button>
      </div>}
      <form className="creator-new-option" onSubmit={(event) => {
        event.preventDefault();
        if (!name.trim() || working) return;
        creator.addOption(name);
        setName("");
      }}>
        <label>
          {t("Nombre de la opción")}
          <input value={name} maxLength={60} disabled={working} onChange={(event) => setName(event.target.value)} />
        </label>
        <button className="secondary-button" type="submit" disabled={working || !name.trim()}>
          <Plus size={16} />
          {t("Añadir opción")}
        </button>
        {options.length > 0 && <button className="secondary-button" type="button" disabled={working}
          onClick={creator.findChanges}>
          <FolderSearch size={16} />
          {search}
        </button>}
      </form>
    </div>
  );
}

function Option({ option, working, onOpen, onRemove, children }: {
  option: ModOptionReview;
  working: boolean;
  onOpen: () => void;
  onRemove: () => void;
  children: ReactNode;
}) {
  const { files, size } = option;
  return (
    <li>
      <div className="creator-option-heading">
        <strong>{option.name}</strong>
        <button className="secondary-button" type="button" disabled={working} onClick={onOpen}
          aria-label={`${t("Abrir carpeta")}: ${option.name}`}>
          <FolderOpen size={16} />
          {t("Abrir carpeta")}
        </button>
        <button className="secondary-button" type="button" disabled={working} onClick={onRemove}
          aria-label={t("Quitar {name}", { name: option.name })}>
          <Trash2 size={16} />
          {t("Quitar")}
        </button>
      </div>
      <ul className="folder-report">
        {files.length > 0
          ? <FolderNote kind={option.unknown.length ? "info" : "good"} files={files}>
            {t("Archivos de la opción: {count} · {size}.", { count: files.length, size: transferSize(size, null) ?? "" })}
          </FolderNote>
          : <FolderNote kind="warning">{t("Todavía no tiene archivos, así que no se incluye en el mod.")}</FolderNote>}
        <PartNotes part={option} />
      </ul>
      {children}
    </li>
  );
}
