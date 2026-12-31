import { Fragment, useId, type ReactNode } from "react";
import { t } from "../i18n";
import { groupOptions, nameInGroup, type GroupedOption } from "./optionGroups";

/** The optional parts of a mod. The player marks the ones that they want, and one of each group. */
export function OptionList<Option extends GroupedOption>({ options, isOn, disabled, detail, onChange }: {
  options: Option[];
  isOn: (option: Option) => boolean;
  disabled: boolean;
  /** What goes next to the name, such as the size. */
  detail: (option: Option) => ReactNode;
  onChange: (id: string, on: boolean) => void;
}) {
  const list = useId();
  return groupOptions(options).map(({ group, options: parts }) => {
    if (group === null) {
      return <Fragment key={parts[0].id}>{parts.map((option) => <label key={option.id}>
        <input type="checkbox" checked={isOn(option)} disabled={disabled}
          onChange={(event) => onChange(option.id, event.currentTarget.checked)} />
        <span>{option.name}</span>
        {detail(option)}
      </label>)}</Fragment>;
    }
    const current = parts.find(isOn);
    return <div key={"group " + group} className="option-group" role="radiogroup" aria-label={group}>
      <p><strong>{group}</strong> {t("Elige una, o ninguna.")}</p>
      <label>
        <input type="radio" name={list + group} checked={!current} disabled={disabled}
          onChange={() => current && onChange(current.id, false)} />
        <span>{t("Ninguna")}</span>
      </label>
      {parts.map((option) => <label key={option.id}>
        <input type="radio" name={list + group} checked={option === current} disabled={disabled}
          onChange={() => onChange(option.id, true)} />
        <span>{nameInGroup(option)}</span>
        {detail(option)}
      </label>)}
    </div>;
  });
}
