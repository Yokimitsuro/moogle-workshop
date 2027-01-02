import { FilePlus, ImagePlus, Paperclip, RefreshCw, Send, X } from "lucide-react";
import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { nameInPath } from "../../shared/nameInPath";
import { useDialog } from "../../shared/useDialog";
import { usePicturePicker } from "../../shared/usePicturePicker";
import { MOST_LETTERS, MOST_PICTURES, reportUrl, systemName } from "./report";
import type { ReportForm } from "./useReport";

/** Tells a problem without leaving the application. */
export function ReportDialog({ report }: { report: ReportForm }) {
  const dialog = useDialog();
  const { state, draft } = report;
  const pictures = usePicturePicker(report.addPicture);
  const canAdd = state.kind !== "sending" && state.kind !== "sent" && draft.pictures.length < MOST_PICTURES;
  return <dialog ref={dialog} className="profile-launch-dialog report-dialog" data-controller-dialog
    aria-labelledby="report-title" onCancel={(event) => { event.preventDefault(); report.close(); }}
    onPaste={(event) => {
      const files = [...event.clipboardData.files].filter((file) => file.type.startsWith("image/"));
      if (files.length === 0) return;
      event.preventDefault();
      if (canAdd) files.forEach((file) => void pictures.use(file));
    }}>
    {state.kind === "sent" ? <>
      <h2 id="report-title">{t("¡Gracias por avisar!")}</h2>
      <p><a href={state.url} target="_blank" rel="noopener noreferrer">{t("Ver en GitHub")}</a></p>
      <div className="profile-launch-actions">
        <button type="button" autoFocus className="primary-button" data-close-question onClick={report.close}>
          {t("Cerrar")}
        </button>
      </div>
    </> : <ReportFields report={report} canAdd={canAdd} pictures={pictures} />}
  </dialog>;
}

function ReportFields({ report, canAdd, pictures }: {
  report: ReportForm; canAdd: boolean; pictures: ReturnType<typeof usePicturePicker>;
}) {
  const { draft, state, write } = report;
  const sending = state.kind === "sending";
  return <form onSubmit={(event) => { event.preventDefault(); void report.send(); }}>
    <h2 id="report-title">{t("Informar de un fallo")}</h2>
    <label className="report-field">
      {t("¿Qué ha pasado?")}
      <textarea autoFocus required rows={5} maxLength={MOST_LETTERS} disabled={sending} value={draft.text}
        placeholder={t("Qué estabas haciendo, con qué mod y qué salió mal.")}
        onChange={(event) => write({ text: event.target.value })} />
    </label>
    <label className="report-field">
      {t("Juego")}
      <select value={draft.game} disabled={sending} onChange={(event) => write({ game: event.target.value })}>
        <option value="">{t("No es de un juego")}</option>
        {Object.entries(gameLabels).map(([id, name]) => <option key={id} value={id}>{name}</option>)}
      </select>
    </label>
    <div className="report-pictures">
      {draft.pictures.map((picture, at) => <span key={at + picture.slice(-40)}>
        <img src={picture} alt={t("Foto {number}", { number: at + 1 })} />
        <button type="button" className="icon-button" disabled={sending} title={t("Quitar")}
          aria-label={t("Quitar la foto {number}", { number: at + 1 })} onClick={() => report.removePicture(at)}>
          <X size={15} />
        </button>
      </span>)}
      {draft.pictures.length < MOST_PICTURES && <button type="button" className="secondary-button"
        disabled={!canAdd} onClick={pictures.choose}>
        <ImagePlus size={16} />{t("Añadir foto")}
      </button>}
      {pictures.picker}
      {!draft.file && <button type="button" className="secondary-button" disabled={sending}
        onClick={() => void report.chooseFile()}>
        <FilePlus size={16} />{t("Añadir archivo")}
      </button>}
    </div>
    {draft.file ? <p className="report-file">
      <Paperclip size={15} aria-hidden="true" />
      <span>
        <strong>{nameInPath(draft.file)}</strong>
        {t("No se publica: solo lo puede ver quien hace la app.")}
      </span>
      <button type="button" className="icon-button" disabled={sending} title={t("Quitar")}
        aria-label={t("Quitar") + ": " + nameInPath(draft.file)} onClick={() => write({ file: null })}>
        <X size={15} />
      </button>
    </p> : draft.pictures.length === 0 && <p className="report-note">
      {t("Ayuda mucho una captura, que puedes pegar con {keys}, o tu partida.", { keys: systemName() === "Mac" ? "⌘V" : "Ctrl+V" })}
    </p>}
    {[pictures.error, report.fileError].map((error) => error &&
      <p key={error} className="mod-action-error" role="alert">{error}</p>)}
    <p className="report-note">
      {t("Se publica en GitHub, con la versión de la app y tu sistema. No pongas datos personales.")}
    </p>
    {state.kind === "failed" && <p className="mod-action-error" role="alert">
      {t("No se ha podido enviar. Inténtalo otra vez o ponlo tú en GitHub.")}{" "}
      <a href={reportUrl(draft, report.about)} target="_blank" rel="noopener noreferrer">{t("Abrir GitHub")}</a>
      {(draft.file || draft.pictures.length > 0) && <><br />{t("Allí tendrás que volver a añadir las fotos y el archivo.")}</>}
    </p>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-question onClick={report.close}>{t("Cerrar")}</button>
      <button type="submit" className="primary-button" disabled={sending || !draft.text.trim()} aria-busy={sending}>
        {sending ? <RefreshCw className="spinning" size={16} /> : <Send size={16} />}
        {sending ? t("Enviando…") : t("Enviar")}
      </button>
    </div>
  </form>;
}
