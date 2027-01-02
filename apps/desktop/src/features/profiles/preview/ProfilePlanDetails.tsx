import { useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import { t } from "../../../i18n";
import { previewProfilePlan } from "../../../api/plans";
import { resolveModProfile } from "../../../api/profiles";
import { errorText, explainError } from "../../../shared/nativeErrors";
import { PlanPreviewPanel } from "./PlanPreviewPanel";
import { profilePreviewKey } from "./profilePreviewKey";
import { describeIssue } from "./resolutionIssues";
import type { ModSummary, PatchPlanPreview, ProfileSummary, ResolutionReport } from "../../../types";

export function ProfilePlanDetails({ profile, packages, busy }: {
  profile: ProfileSummary; packages: ModSummary[]; busy: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [retry, setRetry] = useState(0);
  const [result, setResult] = useState<{
    key: string; report: ResolutionReport | null; preview: PatchPlanPreview | null; error: string | null;
  } | null>(null);
  const key = profilePreviewKey(profile, packages) + ":" + retry;
  const hasMods = profile.mods.some((mod) => mod.enabled);
  useEffect(() => {
    if (!open || busy || !profile.gameId || !hasMods) return;
    setResult(null);
    let cancelled = false;
    // Rapid ordering changes settle before expensive package verification begins.
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const report = await resolveModProfile(profile.id);
          if (cancelled) return;
          if (report.profile !== profile.id) throw new Error("Profile mismatch");
          const preview = report.issues.length ? null : await previewProfilePlan(profile.id);
          if (!cancelled) setResult({ key, report, preview, error: null });
        } catch (reason) {
          if (!cancelled) setResult({ key, report: null, preview: null,
            error: errorText(reason) });
        }
      })();
    }, 160);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [open, busy, key, profile.id, profile.gameId, hasMods]);
  const current = result?.key === key ? result : null;
  return <details className="profile-plan-details" onToggle={(event) => setOpen(event.currentTarget.open)}>
    <summary>{t("Vista previa de cambios (avanzado)")}</summary>
    {open && <div>
      <p>{t("Cambios previstos para {profile}. Consultarlos es opcional; todavía no se aplican al juego.", { profile: profile.name })}</p>
      {!profile.gameId ? <p>{t("Perfil antiguo de colección · crea uno por juego")}</p>
        : !hasMods ? <p>{t("Este perfil no tiene mods activados.")}</p>
        : busy || !current ? <p role="status"><RefreshCw className="spinning" size={14} /> {t("Verificando paquetes…")}</p>
        : current.error ? <div role="alert">
          <p>{t("No se pudo calcular la vista previa.")}</p><p>{explainError(current.error)}</p>
          <button type="button" className="secondary-button" onClick={() => setRetry((value) => value + 1)}>{t("Reintentar")}</button>
        </div> : current.report?.issues.length ? <div role="alert">
          <strong>{t("Problemas de compatibilidad")}</strong>
          <ul>{current.report.issues.map((issue, index) => <li key={index}>{describeIssue(issue)}</li>)}</ul>
        </div> : current.preview ? <PlanPreviewPanel key={current.preview.previewId} preview={current.preview} onRefresh={() => setRetry((value) => value + 1)} /> : null}
    </div>}
  </details>;
}
