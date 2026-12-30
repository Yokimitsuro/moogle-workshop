import { useEffect, useId, useRef, useState } from "react";
import { t } from "../../../i18n";
import { readPreviewPage } from "../../../api/plans";
import { formatBytes } from "../../../shared/formatBytes";
import { PreviewPagination } from "./PreviewPagination";
import { actionLabel } from "./planActions";
import type { PatchPlanPreview } from "../../../types";

export function PlanPreviewPanel({ preview: initialPreview, onRefresh }: { preview: PatchPlanPreview; onRefresh: () => void }) {
  const titleId = useId();
  const [preview, setPreview] = useState(initialPreview);
  const [request, setRequest] = useState({ operations: 0, conflicts: 0 });
  const [loading, setLoading] = useState(false);
  const [pageError, setPageError] = useState(false);
  const operationList = useRef<HTMLDivElement>(null);
  const conflictList = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (request.operations === 0 && request.conflicts === 0 && preview === initialPreview) return;
    let cancelled = false;
    setLoading(true); setPageError(false);
    void readPreviewPage(initialPreview.previewId, request.operations, request.conflicts).then((page) => {
      if (cancelled) return;
      if (page.previewId !== initialPreview.previewId) throw new Error("Preview mismatch");
      setPreview(page);
    }).catch(() => { if (!cancelled) setPageError(true); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
    // Only a page selection starts a request; the returned page must not trigger another one.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPreview.previewId, request.operations, request.conflicts]);
  useEffect(() => { operationList.current?.scrollTo({ top: 0 }); }, [preview.operationOffset]);
  useEffect(() => { conflictList.current?.scrollTo({ top: 0 }); }, [preview.conflictOffset]);
  return (
    <section className="plan-preview-panel" aria-labelledby={titleId} aria-busy={loading}>
      <div className="plan-preview-heading">
        <div>
          <h3 id={titleId}>{t("Cambios previstos")}</h3>
        </div>
        <div className="plan-metrics">
          <span>
            <strong>{preview.operationCount}</strong> {t("operaciones")}
          </span>
          <span>
            <strong>{formatBytes(preview.requiredStagingBytes)}</strong> {t("de espacio temporal")}
          </span>
          <span>
            <strong>{preview.verifiedPackages}</strong> {t("paquetes verificados")}
          </span>
        </div>
      </div>

      {!preview.installationBound && (
        <div className="plan-boundary-note">
          {t("Esto es solo una vista previa. No cambia nada en el juego.")}
        </div>
      )}

      {preview.conflictCount > 0 && (
        <div className="plan-conflicts">
          <strong>{preview.conflictCount} {t("colisiones requieren revisión")}</strong>
          <div ref={conflictList} id={`${titleId}-conflicts`} className="plan-conflict-list">
          {preview.conflicts.map((conflict) => (
            <div
              className="plan-conflict-row"
              key={`${conflict.target.kind}:${conflict.target.value}`}
              tabIndex={0}
            >
              <code>{conflict.target.value}</code>
              <span>{conflict.mods.join(" → ")}</span>
            </div>
          ))}
          </div>
          <PreviewPagination total={preview.conflictCount} offset={preview.conflictOffset} pageSize={preview.pageSize}
            busy={loading} controls={`${titleId}-conflicts`} onPage={(conflicts) => setRequest((current) => ({ ...current, conflicts }))} />
        </div>
      )}

      <div className="plan-operation-list" ref={operationList} id={`${titleId}-operations`}>
        {preview.operations.length ? (
          preview.operations.map((operation) => (
            <div className="plan-operation-row" key={operation.order} tabIndex={0}>
              <span className="plan-operation-order">
                {String(operation.order).padStart(3, "0")}
              </span>
              <span className={`plan-action action-${operation.action}`}>
                {actionLabel(operation.action)}
              </span>
              <div>
                <code>{operation.target.value}</code>
                <span>
                  {operation.sourceMod}
                  {operation.contentPath ? ` · ${operation.contentPath}` : ""}
                </span>
              </div>
              <span className="plan-operation-size">
                {operation.size === null ? "—" : formatBytes(operation.size)}
              </span>
            </div>
          ))
        ) : (
          <p className="plan-empty">{t("El perfil no contiene operaciones activas.")}</p>
        )}
      </div>
      <PreviewPagination total={preview.operationCount} offset={preview.operationOffset} pageSize={preview.pageSize}
        busy={loading} controls={`${titleId}-operations`} onPage={(operations) => setRequest((current) => ({ ...current, operations }))} />
      {loading && <p role="status">{t("Cargando página…")}</p>}
      {pageError && <div role="alert"><p>{t("No se pudo cargar la página. Actualiza la vista previa para continuar.")}</p>
        <button type="button" className="secondary-button" onClick={onRefresh}>{t("Actualizar vista previa")}</button></div>}
    </section>
  );
}
