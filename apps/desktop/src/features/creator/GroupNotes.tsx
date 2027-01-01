import { t } from "../../i18n";

/**
 * What a group is, and which options exclude each other. `id` is the list of the names already written.
 * `previewed`: the page already shows how the groups look, so only the unfinished ones are listed.
 */
export function GroupNotes({ id, groups, previewed = false }: {
  id: string;
  groups: { title: string; options: string[] }[];
  previewed?: boolean;
}) {
  const listed = previewed ? groups.filter(({ options }) => options.length === 1) : groups;
  return <>
    <datalist id={id}>{groups.map(({ title }) => <option key={title} value={title} />)}</datalist>
    <p>{t("Si de varias opciones solo se puede elegir una, como el color de un traje, escribe en todas el mismo grupo.")}</p>
    {listed.length > 0 && <ul className="creator-groups">
      {listed.map(({ title, options }) => <li key={title}>
        <strong>{title}</strong>
        {" · "}
        {options.length > 1
          ? t("Se elige una, o ninguna: {options}.", { options: options.join(", ") })
          : t("Solo tiene {option}. Escribe este grupo también en las otras.", { option: options[0] })}
      </li>)}
    </ul>}
  </>;
}
