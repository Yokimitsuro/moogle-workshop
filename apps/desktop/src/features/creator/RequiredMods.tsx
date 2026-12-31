import { Plus, X } from "lucide-react";
import { useState } from "react";
import { t } from "../../i18n";
import { gitHubRepository } from "../sources/externalSources";

/** The other mods that this one needs. The player who adds it is asked to add them too. */
export function RequiredMods({ mods, disabled, onChange }: {
  mods: string[];
  disabled: boolean;
  onChange: (mods: string[]) => void;
}) {
  const [text, setText] = useState("");
  const [isWrong, setIsWrong] = useState(false);

  function add() {
    if (!text.trim()) return;
    const name = gitHubRepository(text);
    setIsWrong(name === null);
    if (name === null) return;
    setText("");
    if (!mods.some((other) => other.toLowerCase() === name.toLowerCase())) onChange([...mods, name]);
  }

  return (
    <div className="creator-needs">
      <label>
        {t("Otros mods que necesita (opcional)")}
        <span>
          <input value={text} maxLength={300} disabled={disabled} spellCheck={false} aria-invalid={isWrong}
            placeholder={t("https://github.com/… o Autor/Repositorio")}
            onChange={(event) => { setText(event.target.value); setIsWrong(false); }}
            onBlur={add}
            onKeyDown={(event) => {
              if (event.key !== "Enter") return;
              // The mod is not saved yet.
              event.preventDefault();
              add();
            }} />
          <button className="secondary-button" type="button" disabled={disabled || !text.trim()} onClick={add}>
            <Plus size={16} />
            {t("Añadir")}
          </button>
        </span>
      </label>
      {isWrong
        ? <small role="alert">{t("Tiene que ser un mod de GitHub: escribe su dirección, o autor/repositorio.")}</small>
        : <small>{t("Si tu mod no funciona sin otro de GitHub, ponlo aquí. A quien añada el tuyo le preguntamos si quiere los dos.")}</small>}
      {mods.length > 0 && <ul>
        {mods.map((mod) => <li key={mod}>
          <a href={"https://github.com/" + mod} target="_blank" rel="noopener noreferrer">{mod}</a>
          <button className="icon-button" type="button" disabled={disabled}
            aria-label={t("Quitar {name}", { name: mod })} title={t("Quitar {name}", { name: mod })}
            onClick={() => onChange(mods.filter((other) => other !== mod))}>
            <X size={16} />
          </button>
        </li>)}
      </ul>}
    </div>
  );
}
