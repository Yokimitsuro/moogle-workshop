import { useRef, useState } from "react";
import {
  addModOption, chooseExtractionFolder, chooseModDestination, chooseModFolder, chooseModFolderDestination, chooseModIcon, createMod,
  extractGame, extractionInfo, openFilesFolder, reviewModFolder, type ModFolderSource,
} from "../../api/creator";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { ExtractedGame, ExtractionInfo, ModChoices, ModDestination, ModDetails, ProductSlot } from "../../types";
import { preferredInstallation } from "../installations/products";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { ImportedMod } from "../sources/ImportedProfile";
import { isImportCancelled, type ImportOperationRunner } from "../sources/importOperation";
import type { NeededMods } from "../sources/useNeededMods";
import { loadMemory, rememberAuthor, rememberChoices, rememberFolder } from "./creatorMemory";
import { canCreate, emptyDraft, modFileName, withFolder, withOption, withReview, type ModDraft } from "./modDraft";

/** Where the new mod is: a file or a folder of the player, or the library. */
export type ModResult =
  | { kind: "file" | "folder"; path: string; hasRelease: boolean }
  | { kind: "library"; imported: ImportedMod };

/** Makes a mod from the files of a folder. The page can be left and opened again. */
export function useModCreator({ products, profiles, needed, run }: {
  products: ProductSlot[];
  profiles: ModProfiles;
  needed: NeededMods;
  run: ImportOperationRunner;
}) {
  const [draft, setDraft] = useState<ModDraft>(emptyDraft);
  /** Null when the chosen game cannot be extracted. */
  const [info, setInfo] = useState<ExtractionInfo | null>(null);
  /** The key of an encrypted game. It only lives here, and it is forgotten with the game. */
  const [key, setKey] = useState("");
  const [withRemastered, setWithRemastered] = useState(true);
  const [extracted, setExtracted] = useState<ExtractedGame | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ModResult | null>(null);
  const chosenGame = useRef("");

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

  function rootOf(game: string): string | null {
    const product = products.find((item) => item.games.includes(game));
    return product ? preferredInstallation(product)?.root ?? null : null;
  }

  function sourceOf(folder: string, game: string): ModFolderSource {
    return { folder, game, root: rootOf(game), key: key.trim() || null };
  }

  async function look(folder: string, game: string) {
    setExtracted(null);
    // The files of the last folder must not be taken for the ones of this one.
    setDraft((current) => withFolder(current, folder));
    const review = await run((operation) => reviewModFolder(sourceOf(folder, game), operation), t("Operación cancelada."));
    rememberFolder(game, folder);
    setDraft((current) => withReview(current, review));
  }

  function chooseGame(game: string) {
    if (game === draft.game) return;
    chosenGame.current = game;
    const { author, folders, choices } = loadMemory();
    setDraft({
      ...emptyDraft, game, author: draft.author || author, folder: folders[game] ?? null, ...choices[game],
    });
    setInfo(null);
    setKey("");
    setExtracted(null);
    setError(null);
    setResult(null);
    extractionInfo(game)
      .then((next) => { if (chosenGame.current === game) setInfo(next); })
      .catch((reason: unknown) => setError(errorText(reason)));
  }

  function extract() {
    const { game } = draft;
    const root = rootOf(game);
    if (!root) return;
    void attempt(async () => {
      const destination = await chooseExtractionFolder();
      if (!destination) return;
      const done = await run(
        (operation) => extractGame({ game, root, destination, withRemastered, key: key.trim() || null }, operation),
        t("Extracción cancelada. Si vuelves a extraer el juego en la misma carpeta, seguirá por donde iba."),
      );
      rememberFolder(game, done.folder);
      setExtracted(done);
      setDraft((current) => ({ ...withFolder(current, done.folder), review: null }));
    });
  }

  function chooseFolder() {
    void attempt(async () => {
      const folder = await chooseModFolder();
      if (folder) await look(folder, draft.game);
    });
  }

  /** It does not hide what the page says, such as where the new mod is. */
  function openFolder(folder: string) {
    openFilesFolder(folder).catch((reason: unknown) => setError(errorText(reason)));
  }

  /** Makes its folder and opens it, so that the player can put the files there. */
  function addOption(name: string) {
    void attempt(async () => {
      if (!draft.folder) return;
      const option = await addModOption(draft.folder, name);
      setDraft((current) => withOption(current, option));
      await openFilesFolder(option.folder);
    });
  }

  /** Goes back to choosing between extracting the game and using another folder. */
  function leaveFolder() {
    rememberFolder(draft.game, null);
    setExtracted(null);
    setError(null);
    setResult(null);
    setDraft((current) => ({ ...emptyDraft, game: current.game, author: current.author }));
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

  /** The files do not say them, so they are remembered with the folder. */
  function choose(choices: Partial<ModChoices>) {
    write(choices);
    rememberChoices(draft.game, { ...draft, ...choices });
  }

  async function create(destination: ModDestination) {
    const { folder, game, name, author, version, description, groups, needs, icon } = draft;
    if (!folder || !canCreate(draft)) return null;
    const details = { name, author, version, description, groups, needs, icon: icon?.path ?? null };
    const created = await run(
      (operation) => createMod(sourceOf(folder, game), details, destination, operation),
      t("Operación cancelada. No se ha guardado el mod."),
    );
    rememberAuthor(author);
    // The folder can have new files since it was chosen.
    setDraft((current) => ({ ...current, review: created.review }));
    return created;
  }

  function saveFile() {
    void attempt(async () => {
      const path = await chooseModDestination(modFileName(draft));
      if (!path) return;
      await save({ kind: "file", path });
    });
  }

  function saveFolder() {
    void attempt(async () => {
      const path = await chooseModFolderDestination();
      if (path) await save({ kind: "folder", path });
    });
  }

  async function save(destination: Exclude<ModDestination, { kind: "library" }>) {
    const created = await create(destination);
    if (created?.path) setResult({ kind: destination.kind, path: created.path, hasRelease: created.hasRelease });
  }

  function addToLibrary() {
    void attempt(async () => {
      const mod = (await needed.addWith(draft.game, () => create({ kind: "library" })))?.importedMod;
      if (mod) setResult({ kind: "library", imported: { mod, profiles: await profiles.registerImport(mod) } });
    });
  }

  return {
    draft,
    extraction: info && {
      info, installed: rootOf(draft.game) !== null, withRemastered, setWithRemastered, key, setKey, extract,
    },
    extracted,
    working,
    error,
    result,
    ready: canCreate(draft) && !working,
    chooseGame,
    chooseFolder,
    leaveFolder,
    openFolder,
    addOption,
    findChanges: () => void attempt(async () => { if (draft.folder) await look(draft.folder, draft.game); }),
    chooseIcon,
    removeIcon: () => setDraft((current) => ({ ...current, icon: null })),
    write,
    choose,
    saveFile,
    saveFolder,
    addToLibrary,
  };
}

export type ModCreator = ReturnType<typeof useModCreator>;

/** How the chosen game is extracted. */
export type Extraction = NonNullable<ModCreator["extraction"]>;
