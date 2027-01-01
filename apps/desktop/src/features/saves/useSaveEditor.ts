import { useEffect, useMemo, useState } from "react";
import {
  changeSave, chooseSaves, copySave, exportSave, findSaves, getSaveSections, openSaves, undoSave,
} from "../../api/saves";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { ComputerSaves, CopyTarget, ProductSlot, SaveFile, SaveSection, SaveSlot } from "../../types";
import { checkedInstallations } from "../installations/products";
import { readChanges, type Draft } from "./saveDraft";
import { allSources, type OpenedSaves } from "./saveSources";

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
  const [opened, setOpened] = useState<OpenedSaves[]>([]);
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
    setOpened((current) => current.map((one) => one.file.path === file.path ? { ...one, file } : one));
  }

  const look = () => work(async () => {
    setComputer(await findSaves(roots));
    // One that is not there any more is only left out.
    const again = await Promise.allSettled(opened.map(async ({ from, file }) =>
      (await openSaves(file.path)).map((now) => ({ from, file: now }))));
    setOpened(again.flatMap((one) => one.status === "fulfilled" ? one.value : []));
  });

  const places = roots.join("\n");
  useEffect(() => {
    // The game can have saved since the last time.
    if (isOpen) void look();
  }, [isOpen, places]);

  /** Returns the files of what the player chose. There are none when it goes wrong. */
  async function open(what: "file" | "folder"): Promise<SaveFile[]> {
    let files: SaveFile[] = [];
    await work(async () => {
      const from = await chooseSaves(what);
      if (!from) return;
      files = await openSaves(from);
      const known = new Set(sources.map(({ file }) => file.path));
      const added = files.filter(({ path }) => !known.has(path)).map((file) => ({ from, file }));
      setOpened((current) => [...current, ...added]);
    });
    return files;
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
    /** The other games of the same copy go with it. */
    close: (path: string) => setOpened((current) => {
      const from = current.find(({ file }) => file.path === path)?.from;
      return current.filter((one) => one.from !== from);
    }),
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
