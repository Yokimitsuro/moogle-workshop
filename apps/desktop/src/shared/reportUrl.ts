import { t } from "../i18n";
import { PRODUCT_NAME } from "./branding";

const NEW_ISSUE = "https://github.com/Yokimitsuro/moogle-workshop/issues/new";

const systems = ["Windows", "Mac", "Linux"];

/** The page of GitHub to tell a problem, with the questions written. The player sees all of it before sending it. */
export function reportUrl(version: string): string {
  const system = systems.find((name) => navigator.userAgent.includes(name));
  const body = [
    `**${t("¿Qué ha pasado? Puedes pegar una captura.")}**`, "", "",
    `**${t("¿Con qué juego y qué mod? ¿Es de Steam o de Epic?")}**`, "", "",
    [`${PRODUCT_NAME} ${version}`.trim(), system].filter(Boolean).join(" · "),
  ].join("\n");
  return `${NEW_ISSUE}?${new URLSearchParams({ body })}`;
}
