import { useEffect, useRef } from "react";
import { t } from "../../i18n";
import { OptionList } from "../../shared/OptionList";
import { changeOption } from "../../shared/optionGroups";
import { transferSize } from "../../shared/transferSize";
import type { RepositoryOption } from "../../types";

/** Asks for the optional parts of a mod, such as a song. Only the marked ones are downloaded. */
export function OptionChoice({ options, chosen, disabled, onChoose }: {
  options: RepositoryOption[];
  chosen: string[];
  disabled: boolean;
  onChoose: (options: string[]) => void;
}) {
  const question = useRef<HTMLFieldSetElement>(null);
  // It appears after reading the mod, and could be out of the screen.
  useEffect(() => { question.current?.scrollIntoView({ behavior: "smooth", block: "center" }); }, []);
  return <fieldset className="source-options" ref={question} disabled={disabled}>
    <legend className="source-step">{t("Partes opcionales")}</legend>
    <p>{options.every((option) => option.group)
      ? t("Para cambiarlas más adelante, vuelve a añadir el mod.")
      : t("Marca las que quieras, o ninguna. Para cambiarlas más adelante, vuelve a añadir el mod.")}</p>
    <OptionList options={options} disabled={disabled}
      isOn={(option) => chosen.includes(option.id)}
      detail={(option) => option.size > 0 && <small>{transferSize(option.size)}</small>}
      onChange={(id, on) => onChoose(changeOption(options, chosen, id, on))} />
  </fieldset>;
}
