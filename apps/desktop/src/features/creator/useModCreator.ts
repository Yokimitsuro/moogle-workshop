import { useState } from "react";
import {
  chooseModDestination, chooseModFolder, chooseModIcon, createMod, reviewModFolder, type ModFolderSource,
} from "../../api/creator";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { ModDetails, ProductSlot } from "../../types";
import { preferredInstallation } from "../installations/products";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { ImportedMod } from "../sources/ImportedProfile";
import { isImportCancelled, type ImportOperationRunner } from "../sources/importOperation";
import { canCreate, emptyDraft, modFileName, withReview, type ModDraft } from "./modDraft";

/** Where the new mod is: a file of the player or the library. */
export type ModResult = { path: string } | { imported: ImportedMod };

/** Makes a mod from the files of a folder. The page can be left and opened again. */
export function useModCreator({ products, profiles, run }: {
  products: ProductSlot[];
  profiles: ModProfiles;
  run: ImportOperationRunner;
}) {
  const [draft, setDraft] = useState<ModDraft>(emptyDraft);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ModResult | null>(null);

  async function attempt(action: () => Promise<void>) {
    setWorking(true);
    setError(null);
    setResult(null);
    try {
      await action();
    } catch (reason) {
      if (!isImportCancelled(reason)) setError(errorText(reason));
    } finally {
      setWorking(false);
    }
  }

  function sourceOf(folder: string, game: string): ModFolderSource {
    const product = products.find((item) => item.games.includes(game));
    return { folder, game, root: product ? preferredInstallation(product)?.root ?? null : null };
  }

  async function look(folder: string, game: string) {
    setDraft((current) => ({ ...current, folder, game }));
    try {
      const review = await run((operation) => reviewModFolder(sourceOf(folder, game), operation), t("Operación cancelada."));
      setDraft((current) => withReview(current, review));
    } catch (reason) {
      // The files of the last folder must not be taken for the ones of this one.
      setDraft((current) => ({ ...current, folder: null, review: null }));
      throw reason;
    }
  }

  function chooseGame(game: string) {
    if (game === draft.game) return;
    const { folder } = draft;
    if (folder) void attempt(() => look(folder, game));
    else setDraft((current) => ({ ...current, game }));
  }

  function chooseFolder() {
    void attempt(async () => {
      const folder = await chooseModFolder();
      if (folder) await look(folder, draft.game);
    });
  }

  function chooseIcon() {
    void attempt(async () => {
      const icon = await chooseModIcon();
      if (icon) setDraft((current) => ({ ...current, icon }));
    });
  }

  function write(details: Partial<ModDetails>) {
    setResult(null);
    setDraft((current) => ({ ...current, ...details }));
  }

  async function create(destination: string | null) {
    const { folder, game, name, author, version, description, icon } = draft;
    if (!folder || !canCreate(draft)) return null;
    const details = { name, author, version, description, icon: icon?.path ?? null };
    const created = await run(
      (operation) => createMod(sourceOf(folder, game), details, destination, operation),
      t("Operación cancelada. No se ha guardado el mod."),
    );
    // The folder can have new files since it was chosen.
    setDraft((current) => ({ ...current, review: created.review }));
    return created.importedMod;
  }

  function saveFile() {
    void attempt(async () => {
      const path = await chooseModDestination(modFileName(draft));
      if (!path) return;
      await create(path);
      setResult({ path });
    });
  }

  function addToLibrary() {
    void attempt(async () => {
      const mod = await create(null);
      if (mod) setResult({ imported: { mod, profiles: await profiles.registerImport(mod, []) } });
    });
  }

  return {
    draft,
    working,
    error,
    result,
    ready: canCreate(draft) && !working,
    chooseGame,
    chooseFolder,
    chooseIcon,
    removeIcon: () => setDraft((current) => ({ ...current, icon: null })),
    write,
    saveFile,
    addToLibrary,
  };
}

export type ModCreator = ReturnType<typeof useModCreator>;
