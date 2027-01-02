import { useEffect, useMemo, useState } from "react";
import {
  changeSave, chooseSaves, copySave, exportSave, findSaves, getSaveSections, openSaves, undoSave,
} from "../../api/saves";
import { t } from "../../i18n";
import { errorText, isOtherSave } from "../../shared/nativeErrors";
import type { ComputerSaves, CopyTarget, ProductSlot, SaveFile, SaveSection, SaveSlot } from "../../types";
import { checkedInstallations } from "../installations/products";
import { readChanges, stillChanged, type Draft } from "./saveDraft";
import { allSources, fileNameOf, type OpenedSaves } from "./saveSources";

/** The save that is being edited. What was typed stays when the player looks at another page. */
export interface Editing {
  path: string;
  slot: SaveSlot;
  sections: SaveSection[];
  draft: Draft;
}

const placeOf = (path: string, { name, mark }: SaveSlot) => ({ path, slot: name, mark });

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
      // The player sees the one of now, to decide again.
      if (isOtherSave(reason)) await readAll().catch(() => undefined);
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

  /** The game can have saved in the one that is being edited. */
  async function readAgain({ path, slot, draft }: Editing, files: SaveFile[]) {
    const now = files.find((file) => file.path === path)?.slots.find(({ name }) => name === slot.name);
    if (!now) {
      setEditing(null);
      throw new Error("this save is not there any more");
    }
    const sections = await getSaveSections(placeOf(path, now));
    setEditing({ path, slot: now, sections, draft: stillChanged(sections, draft) });
  }

  async function readAll() {
    const found = await findSaves(roots);
    setComputer(found);
    // One that is not there any more is only left out.
    const again = await Promise.allSettled(opened.map(async ({ from, file }) =>
      (await openSaves(file.path)).map((now) => ({ from, file: now }))));
    const files = again.flatMap((one) => one.status === "fulfilled" ? one.value : []);
    setOpened(files);
    if (editing) await readAgain(editing, [...found.saves, ...files].map(({ file }) => file));
  }

  const look = () => work(readAll);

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
      files.filter(({ path }) => known.has(path)).forEach(keep);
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
      const sections = await getSaveSections(placeOf(path, slot));
      setEditing({ path, slot, sections, draft: {} });
    }),
    setDraft: (draft: Draft) => setEditing((current) => current && { ...current, draft }),
    stopEditing() {
      setEditing(null);
      setError(null);
    },
    saveChanges: ({ path, slot, sections, draft }: Editing) => work(async () => {
      keep(await changeSave(placeOf(path, slot), readChanges(sections, draft)));
      setEditing(null);
      setNotice(t("Partida cambiada. Si algo no te gusta, pulsa Deshacer."));
    }),
    copy: (path: string, slot: SaveSlot, to: string, target: CopyTarget) => work(async () => {
      const places = sources.find(({ file }) => file.path === to)?.file.slots;
      const lost = target === "new" ? undefined : places?.find(({ name }) => name === target.replace);
      keep(await copySave(placeOf(path, slot), to, target, lost?.mark ?? null));
      setChosen(to);
      setNotice(t("Partida copiada. Si algo no te gusta, pulsa Deshacer."));
    }),
    exportSlot: (path: string, slot: SaveSlot) => work(async () => {
      if (await exportSave(placeOf(path, slot), fileNameOf(slot))) setNotice(t("Partida guardada en su propio archivo."));
    }),
    undo: (path: string) => work(async () => {
      keep(await undoSave(path));
      setNotice(t("Tus partidas están como antes del último cambio."));
    }),
  };
}

export type SaveEditor = ReturnType<typeof useSaveEditor>;
