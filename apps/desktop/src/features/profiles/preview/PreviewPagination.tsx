import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from "lucide-react";
import { t } from "../../../i18n";
import { previewPage } from "./previewPageRange";

export function PreviewPagination({ total, offset, pageSize, busy, controls, onPage }: {
  total: number; offset: number; pageSize: number; busy: boolean; controls: string; onPage: (page: number) => void;
}) {
  const { index, pages, first, last } = previewPage(total, offset, pageSize);
  if (!total) return null;
  const actions = [
    { label: t("Primera página"), page: 0, Icon: ChevronsLeft, unavailable: index === 0 },
    { label: t("Página anterior"), page: index - 1, Icon: ChevronLeft, unavailable: index === 0 },
    { label: t("Página siguiente"), page: index + 1, Icon: ChevronRight, unavailable: index === pages - 1 },
    { label: t("Última página"), page: pages - 1, Icon: ChevronsRight, unavailable: index === pages - 1 },
  ];
  return <div className="preview-pagination">
    <span role="status">{t("{first}–{last} de {total}", { first, last, total })}</span>
    {pages > 1 && <div role="group" aria-label={t("Páginas de la vista previa")}>
      {actions.slice(0, 2).map(({ label, page, Icon, unavailable }) => <button key={label} type="button"
        className="icon-button" aria-controls={controls} aria-disabled={busy || unavailable} title={label} aria-label={label}
        onClick={() => { if (!busy && !unavailable) onPage(page); }}><Icon size={18} /></button>)}
      <span>{t("Página {page} de {pages}", { page: index + 1, pages })}</span>
      {actions.slice(2).map(({ label, page, Icon, unavailable }) => <button key={label} type="button"
        className="icon-button" aria-controls={controls} aria-disabled={busy || unavailable} title={label} aria-label={label}
        onClick={() => { if (!busy && !unavailable) onPage(page); }}><Icon size={18} /></button>)}
    </div>}
  </div>;
}
