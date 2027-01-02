import { t } from "../../i18n";
import { PRODUCT_NAME } from "../../shared/branding";
import { useDialog } from "../../shared/useDialog";
import type { News } from "./news";

/** What the update that was just installed brings. */
export function NewsDialog({ version, news, onClose }: {
  version: string; news: News[]; onClose: () => void;
}) {
  const dialog = useDialog();
  return <dialog ref={dialog} className="profile-launch-dialog" data-controller-dialog
    aria-labelledby="news-title" onCancel={(event) => { event.preventDefault(); onClose(); }}>
    <h2 id="news-title">{t("Novedades")}</h2>
    <p>{PRODUCT_NAME} {version}</p>
    <ul className="news-list">
      {news.flatMap(({ changes }) => changes()).map((change) => <li key={change}>{change}</li>)}
    </ul>
    <div className="profile-launch-actions">
      <button type="button" autoFocus className="primary-button" data-close-question onClick={onClose}>
        {t("Entendido")}
      </button>
    </div>
  </dialog>;
}
