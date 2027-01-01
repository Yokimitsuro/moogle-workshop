import { useEffect, useMemo, useState } from "react";
import {
  changeSave, chooseSaves, copySave, exportSave, findSaves, getSaveSections, openSave, undoSave,
} from "../../api/saves";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { ComputerSaves, CopyTarget, ProductSlot, SaveFile, SaveSection, SaveSlot } from "../../types";
import { checkedInstallations } from "../installations/products";
import { readChanges, type Draft } from "./saveDraft";
import { allSources } from "./saveSources";

/** The save that is being edited. What was typed stays when the player looks at another page. */
export interface Editing {
  path: string;
  slot: SaveSlot;
  sections: SaveSection[];
  draft: Draft;
}

const withFile = (computer: ComputerSaves, file: SaveFile): ComputerSaves => ({
  ...computer,
  saves: computer.saves.map((one) => one.file.path === file.path ? { ...one, file } : one),
});

/** The saves of this computer, and the files of a console that the player opens. */
export function useSaveEditor(products: ProductSlot[], isOpen: boolean) {
  const [computer, setComputer] = useState<ComputerSaves | null>(null);
  const [opened, setOpened] = useState<SaveFile[]>([]);
  const [chosen, setChosen] = useState<string | null>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const sources = useMemo(() => allSources(computer, opened), [computer, opened]);
  const selected = sources.find(({ file }) => file.path === chosen)
    ?? sources.find(({ file }) => file.slots.length > 0) ?? sources.at(0) ?? null;
  const roots = products.flatMap((product) => checkedInstallations(product).map(({ root }) => root));

  /** Returns whether it went well. */
  async function work(action: () => Promise<void>): Promise<boolean> {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await action();
      return true;
    } catch (reason) {
      setError(errorText(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }

  function keep(file: SaveFile) {
    setComputer((current) => current && withFile(current, file));
    setOpened((current) => current.map((one) => one.path === file.path ? file : one));
  }

  const look = () => work(async () => {
    setComputer(await findSaves(roots));
    // One that is not there any more is only left out.
    const again = await Promise.allSettled(opened.map(({ path }) => openSave(path)));
    setOpened(again.flatMap((one) => one.status === "fulfilled" ? [one.value] : []));
  });

  const places = roots.join("\n");
  useEffect(() => {
    // The game can have saved since the last time.
    if (isOpen) void look();
  }, [isOpen, places]);

  /** Returns the path of what the player chose, or null. */
  async function open(what: "file" | "folder"): Promise<string | null> {
    let path: string | null = null;
    await work(async () => {
      const choice = await chooseSaves(what);
      if (!choice) return;
      const file = await openSave(choice);
      if (!sources.some((source) => source.file.path === file.path)) setOpened((current) => [...current, file]);
      path = file.path;
    });
    return path;
  }

  return {
    sources,
    selected,
    /** Null until the first search ends. */
    problems: computer?.problems ?? null,
    editing,
    busy,
    error,
    notice,
    look,
    open,
    clearError: () => setError(null),
    select(path: string) {
      setChosen(path);
      setError(null);
      setNotice(null);
    },
    close: (path: string) => setOpened((current) => current.filter((file) => file.path !== path)),
    edit: (path: string, slot: SaveSlot) => work(async () => {
      const sections = await getSaveSections({ path, slot: slot.name });
      setEditing({ path, slot, sections, draft: {} });
    }),
    setDraft: (draft: Draft) => setEditing((current) => current && { ...current, draft }),
    stopEditing() {
      setEditing(null);
      setError(null);
    },
    saveChanges: ({ path, slot, sections, draft }: Editing) => work(async () => {
      keep(await changeSave({ path, slot: slot.name }, readChanges(sections, draft)));
      setEditing(null);
      setNotice(t("Partida cambiada. Si algo no te gusta, pulsa Deshacer."));
    }),
    copy: (path: string, slot: SaveSlot, to: string, target: CopyTarget) => work(async () => {
      keep(await copySave({ path, slot: slot.name }, to, target));
      setChosen(to);
      setNotice(t("Partida copiada. Si algo no te gusta, pulsa Deshacer."));
    }),
    exportSlot: (path: string, slot: SaveSlot) => work(async () => {
      const name = slot.name.split("/").at(-1) ?? slot.name;
      if (await exportSave({ path, slot: slot.name }, name)) setNotice(t("Partida guardada en su propio archivo."));
    }),
    undo: (path: string) => work(async () => {
      keep(await undoSave(path));
      setNotice(t("Tus partidas están como antes del último cambio."));
    }),
  };
}

export type SaveEditor = ReturnType<typeof useSaveEditor>;
