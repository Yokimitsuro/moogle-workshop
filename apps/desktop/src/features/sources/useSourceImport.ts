import { useEffect, useState } from "react";
import { chooseModPackage, chooseSeed, importModPackage } from "../../api/mods";
import type { ImportOperation } from "../../api/operations";
import {
  downloadExternalSource,
  importLocalPakSource,
  importReviewedRepository,
  inspectLegacyArchiveSource,
  inspectLegacyArchiveUrlSource,
  inspectLocalPakSource,
  inspectRepositorySource,
} from "../../api/sources";
import { t } from "../../i18n";
import { archiveExtensions, hasExtension } from "../../shared/modFiles";
import { errorText } from "../../shared/nativeErrors";
import type { CatalogMod, ExternalDownloadResponse, ModSummary, PakSourceReview, RepositoryReview } from "../../types";
import type { ModProfiles } from "../profiles/useModProfiles";
import { classifyExternalUrl, isLegacyArchiveKind, type ExternalSourceReview } from "./externalSources";
import type { ImportedMod } from "./ImportedProfile";
import { isImportCancelled, useImportOperation } from "./importOperation";
import { previewedSource } from "./previewedSource";
import { seedName } from "./seedName";
import { mustChooseGame, suggestedGames } from "./sourceGames";
import { sourceImportState } from "./sourceImportState";
import { suggestedOptions } from "./sourceOptions";
import { useNeededMods } from "./useNeededMods";

function archiveLabel(path: string): string {
  const name = path.toLowerCase();
  if (name.endsWith(".days")) return "Mod de 358/2 Days";
  return name.endsWith(".recoded") ? "Mod de Re:coded" : "Archivo de KHPCPatchManager";
}

export interface SourceState {
  /** What the player wrote or chose: a link or a file. */
  url: string;
  review: ExternalSourceReview | null;
  riskAccepted: boolean;
  /** The games that the mod goes to. */
  games: string[];
  /** The ones that its author wrote in the catalog. */
  listedGames: string[];
  /** The optional parts that the player wants. */
  options: string[];
  error: string | null;
  /** The mod found inside a repository or an archive. */
  repository: RepositoryReview | null;
  /** The name of the profile for a seed. */
  profileName: string;
  /** The PAK files found in a file of this computer, and where it is. */
  pak: PakSourceReview | null;
  localPath: string | null;
  download: ExternalDownloadResponse | null;
}

const emptySource: SourceState = {
  url: "", review: null, riskAccepted: false, games: [], listedGames: [], options: [], error: null,
  repository: null, profileName: "", pak: null, localPath: null, download: null,
};

/** Adds one mod at a time, from a link or from a file. */
export function useSourceImport({ profiles, isPlayable, showSource, setError }: {
  profiles: ModProfiles;
  /** Whether the player has a game. */
  isPlayable: (game: string) => boolean;
  showSource: () => void;
  setError: (error: string | null) => void;
}) {
  const operation = useImportOperation();
  const [source, setSource] = useState<SourceState>(emptySource);
  const [downloading, setDownloading] = useState(false);
  const [choosingFile, setChoosingFile] = useState(false);
  const [importedMods, setImportedMods] = useState<ImportedMod[]>([]);
  const needed = useNeededMods({ run: operation.run, onAdded: accept });
  const { review, repository, pak, localPath, games, riskAccepted } = source;
  const imported = source.download?.state === "imported";
  const status = sourceImportState({
    kind: review?.kind ?? null, review: repository, games, riskAccepted, downloading,
    operationActive: !!operation.progress, imported,
    needsName: !!repository?.seed && !source.profileName.trim(),
  });

  useEffect(() => {
    if (!import.meta.env.DEV) return;
    const preview = previewedSource(new URLSearchParams(window.location.search).get("preview-source"));
    if (preview) setSource({ ...emptySource, ...preview });
  }, []);

  function update(changes: Partial<SourceState>) {
    setSource((current) => ({ ...current, ...changes }));
  }

  function changeUrl(url: string) {
    setSource({ ...emptySource, url });
  }

  function reviewUrl(url = source.url, listedGames: string[] = []) {
    setImportedMods([]);
    try {
      const next = classifyExternalUrl(url);
      setSource({ ...emptySource, url: next.normalizedUrl, review: next, listedGames });
      document.getElementById("source-review")?.scrollIntoView({ behavior: "smooth", block: "center" });
    } catch (reason) {
      setSource((current) => ({ ...emptySource, url: current.url, error: errorText(reason) }));
    }
  }

  function addFromCatalog({ repository: name, games: listedGames }: Pick<CatalogMod, "repository" | "games">) {
    reviewUrl("https://github.com/" + name, listedGames);
    showSource();
  }

  async function accept(mod: ModSummary, options: string[] = []) {
    try {
      const imported = { mod, profiles: await profiles.registerImport(mod, options) };
      setImportedMods((current) => [...current, imported]);
    } catch {
      setError(t("El mod se importó, pero no se pudieron actualizar los perfiles. Reinicia la aplicación."));
    }
  }

  /** Whether the mod can be added with the other ones that it needs. */
  async function acceptsNeeded({ title, dependencies }: RepositoryReview): Promise<boolean> {
    const mods = dependencies.filter((mod) => !mod.isInstalled);
    return mods.length === 0 || needed.ask(title, mods);
  }

  async function add() {
    if (!review || status.disabled) return;
    setDownloading(true);
    setImportedMods([]);
    update({ error: null, download: null });
    try {
      let found = repository;
      let chosen = games;
      if ((review.kind === "git-repository" || isLegacyArchiveKind(review.kind)) && !found) {
        const inspect = review.kind === "git-repository" ? inspectRepositorySource : inspectLegacyArchiveUrlSource;
        const reviewed = await operation.run((run) => inspect(review.normalizedUrl, riskAccepted, run));
        found = reviewed;
        chosen = suggestedGames(reviewed, isPlayable, source.listedGames);
        update({ repository: reviewed, games: chosen, options: suggestedOptions(reviewed) });
        // The player already accepted adding it, so nothing else is asked without a reason.
        if (!reviewed.canImport || reviewed.options.length > 0 || mustChooseGame(reviewed, isPlayable)) return;
      }
      if (found && !await acceptsNeeded(found)) return;
      // Each game of a collection is a different mod.
      const targets = found?.isCollection ? chosen.map((game) => [game]) : [chosen];
      for (const [index, target] of targets.entries()) {
        const download = await needed.addWith(target.at(0) ?? null, () =>
          operation.run((run) => bring(review, found, target, index + 1 < targets.length, run)));
        if (!download) return;
        if (index + 1 === targets.length) update({ download });
        if (download.importedMod) await accept(download.importedMod, source.options);
      }
    } catch (reason) {
      if (!isImportCancelled(reason)) update({ error: errorText(reason) });
    } finally {
      setDownloading(false);
    }
  }

  function bring(
    from: ExternalSourceReview, found: RepositoryReview | null, target: string[], more: boolean,
    run: ImportOperation,
  ) {
    const game = target.at(0) ?? null;
    if (found) {
      return importReviewedRepository(found.token, {
        game: found.detectedGame ?? game, places: target, options: source.options, more,
        profile: found.seed ? source.profileName : null,
      }, riskAccepted, run);
    }
    if (pak && localPath && game) return importLocalPakSource(localPath, pak.sourceSha256, game, riskAccepted, run);
    return downloadExternalSource(from.normalizedUrl, from.kind === "unreal-pak" ? game : null, riskAccepted, run);
  }

  function showFile(path: string, details: Pick<ExternalSourceReview, "kind" | "label" | "readiness">, found: Partial<SourceState>) {
    setSource({ ...emptySource, url: path, localPath: path, review: { normalizedUrl: path, ...details }, ...found });
    showSource();
  }

  /** True when the file holds PAK files. A ZIP without them may still be another kind of mod. */
  async function reviewPak(path: string, isZip: boolean): Promise<boolean> {
    try {
      const found = await operation.run((run) => inspectLocalPakSource(path, run));
      showFile(path, {
        kind: "unreal-pak",
        label: found.files.length > 1 ? "Varios archivos PAK del ordenador" : "Archivo PAK del ordenador",
        readiness: "ready",
      }, { pak: found });
      return true;
    } catch (reason) {
      if (!isZip || isImportCancelled(reason)) throw reason;
      return false;
    }
  }

  async function reviewArchive(path: string, isZip: boolean, mustBeSeed: boolean) {
    const found = await operation.run((run) => inspectLegacyArchiveSource(path, run));
    if (mustBeSeed && !found.seed) {
      throw new Error(t("Ese archivo no es una seed de KH1, KH2 o BBS. Para los demás mods, pulsa Elegir archivo."));
    }
    showFile(path, {
      kind: "legacy-archive",
      label: isZip ? "Archivo ZIP del ordenador" : archiveLabel(path),
      readiness: "translator-required",
    }, {
      repository: found, games: suggestedGames(found, isPlayable), options: suggestedOptions(found),
      profileName: found.seed ? seedName(found.seed.player, profiles.all.map((profile) => profile.name)) : "",
    });
  }

  async function chooseFile(onlySeeds = false) {
    setChoosingFile(true);
    setImportedMods([]);
    setError(null);
    try {
      const path = await (onlySeeds ? chooseSeed() : chooseModPackage());
      if (!path) return;
      const name = path.toLowerCase();
      const isZip = name.endsWith(".zip");
      if (!onlySeeds && (isZip || name.endsWith(".pak")) && await reviewPak(path, isZip)) return;
      if (hasExtension(path, archiveExtensions)) {
        await reviewArchive(path, isZip, onlySeeds);
        return;
      }
      // This file needs no review, so nothing from an earlier link should stay on screen.
      update({ url: "", review: null, download: null });
      const added = await needed.addWith(null, async () => ({
        importedMod: await operation.run((run) => importModPackage(path, run)),
      }));
      if (added) await accept(added.importedMod);
    } catch (reason) {
      if (!isImportCancelled(reason)) setError(errorText(reason));
    } finally {
      setChoosingFile(false);
    }
  }

  return {
    ...source,
    operation,
    imported,
    importedMods,
    needed,
    downloading,
    choosingFile,
    status,
    /** Nothing else can be added until the current mod is finished. */
    working: downloading || !!operation.progress,
    changeUrl,
    reviewUrl,
    acceptRisk: (accepted: boolean) => update({ riskAccepted: accepted }),
    chooseGames: (chosen: string[]) => update({ games: chosen }),
    chooseOptions: (chosen: string[]) => update({ options: chosen }),
    nameProfile: (profileName: string) => update({ profileName }),
    add,
    addFromCatalog,
    chooseFile,
  };
}

export type SourceImport = ReturnType<typeof useSourceImport>;
