import { useState } from "react";
import { sendReport } from "../../api/reports";
import { MOST_PICTURES, newDraft, toReport, type Draft, type StoreOf } from "./report";
import { readReportPicture } from "./reportPicture";

export type ReportState = { kind: "writing" | "sending" | "failed" } | { kind: "sent"; url: string };

/** The form to report a problem. What was written stays when it is closed, until it is sent. */
export function useReport(version: string, storeOf: StoreOf) {
  const [isOpen, setOpen] = useState(false);
  const [draft, setDraft] = useState(newDraft);
  const [state, setState] = useState<ReportState>({ kind: "writing" });

  const write = (changes: Partial<Draft>) => setDraft((current) => ({ ...current, ...changes }));

  async function addPicture(file: Blob): Promise<boolean> {
    const picture = await readReportPicture(file);
    setDraft((current) => ({ ...current, pictures: [...current.pictures, picture].slice(0, MOST_PICTURES) }));
    return true;
  }

  async function send() {
    setState({ kind: "sending" });
    try {
      setState({ kind: "sent", url: await sendReport(toReport(draft, { version, storeOf })) });
    } catch {
      setState({ kind: "failed" });
    }
  }

  function close() {
    setOpen(false);
    if (state.kind !== "sent") return;
    setDraft(newDraft());
    setState({ kind: "writing" });
  }

  return {
    about: { version, storeOf }, isOpen, draft, state, write, addPicture, send, close,
    open: () => setOpen(true),
    removePicture: (at: number) => write({ pictures: draft.pictures.filter((_, index) => index !== at) }),
  };
}

export type ReportForm = ReturnType<typeof useReport>;
