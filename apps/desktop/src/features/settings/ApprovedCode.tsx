import { useEffect, useState } from "react";
import { ShieldCheck } from "lucide-react";
import { forgetApprovedCode, getApprovedMods, type ApprovedMods } from "../../api/play";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";

/** Lists the mods that Play may run without asking, and withdraws that permission. */
export function ApprovedCode() {
  const [approved, setApproved] = useState<ApprovedMods | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    getApprovedMods().then(
      (value) => { if (alive) setApproved(value); },
      (reason) => { if (alive) setError(String(reason)); },
    );
    return () => { alive = false; };
  }, []);
  async function forget() {
    setBusy(true); setError(null);
    try { await forgetApprovedCode(); setApproved({ mods: [], loaderOnly: false }); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <ApprovedCodePanel approved={approved} busy={busy} error={error} onForget={() => void forget()} />;
}

export function ApprovedCodePanel({ approved, busy, error, onForget }: {
  approved: ApprovedMods | null; busy: boolean; error: string | null; onForget: () => void;
}) {
  const mods = approved?.mods ?? [];
  return <section className="preferences-panel approved-code" aria-labelledby="approved-code-title">
    <div>
      <h2 id="approved-code-title"><ShieldCheck size={20} /> {t("Mods autorizados")}</h2>
      <p>{t("Los mods que autorizas pueden ejecutar código en el juego sin volver a preguntarte. Si alguno cambia, se te pregunta otra vez.")}</p>
      {mods.length > 0 && <details>
        <summary>{t("Ver mods ({count})", { count: mods.length })}</summary>
        <ul>{mods.map((name, index) => <li key={index}>{name}</li>)}</ul>
      </details>}
      {approved && mods.length === 0 && <p role="status">{approved.loaderOnly
        ? t("Solo está autorizado el cargador de mods.")
        : t("Todavía no has autorizado ninguno.")}</p>}
      {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
    </div>
    {approved && (mods.length > 0 || approved.loaderOnly) && <button type="button"
      className="secondary-button" disabled={busy} onClick={onForget}>{t("Olvidar autorizaciones")}</button>}
  </section>;
}
