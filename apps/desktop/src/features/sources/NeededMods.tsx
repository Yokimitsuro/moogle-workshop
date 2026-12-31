import { useState } from "react";
import { Plus } from "lucide-react";
import { t } from "../../i18n";
import { useDialog } from "../../shared/useDialog";
import type { RepositoryReview } from "../../types";
import { catalogOwner, catalogTitle } from "../catalog/catalogFilters";

type Dependency = RepositoryReview["dependencies"][number];

export interface NeededQuestion {
  /** The mod that is being added. */
  title: string;
  /** The ones that it needs and the player does not have. */
  mods: Dependency[];
  answer: (accepted: boolean) => void;
}

/** Asks before adding other mods. Without them this one does not work, so a no adds nothing. */
export function NeededMods({ question }: { question: NeededQuestion }) {
  const dialog = useDialog();
  const [refused, setRefused] = useState(false);
  const { title: name, mods, answer } = question;
  const close = () => refused ? answer(false) : setRefused(true);
  const isOne = mods.length === 1;
  return <dialog ref={dialog} className="profile-launch-dialog" data-controller-dialog
    aria-labelledby="needed-mods-title" onCancel={(event) => { event.preventDefault(); close(); }}>
    <h2 id="needed-mods-title">{refused
      ? t("No se ha añadido nada")
      : isOne ? t("Este mod necesita otro") : t("Este mod necesita otros")}</h2>
    {refused
      ? <p role="status">{isOne
        ? t("{name} no funciona sin ese otro mod, así que no se ha añadido ninguno de los dos.", { name })
        : t("{name} no funciona sin esos otros mods, así que no se ha añadido ninguno.", { name })}</p>
      : <>
        <p>{isOne
          ? t("{name} no funciona sin este mod. ¿Quieres añadirlo también?", { name })
          : t("{name} no funciona sin estos mods. ¿Quieres añadirlos también?", { name })}</p>
        <ul className="mod-profile-affected">
          {mods.map((mod) => <li key={mod.url}>
            <a href={mod.url} target="_blank" rel="noopener noreferrer">{catalogTitle(mod.name)}</a>
            {" · "}{catalogOwner(mod.name)}
          </li>)}
        </ul>
      </>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-question onClick={close}>
        {refused ? t("Cerrar") : t("Cancelar")}
      </button>
      {!refused && <button type="button" autoFocus className="primary-button" onClick={() => answer(true)}>
        <Plus size={15} />{isOne ? t("Añadir los dos") : t("Añadir todos")}
      </button>}
    </div>
  </dialog>;
}
