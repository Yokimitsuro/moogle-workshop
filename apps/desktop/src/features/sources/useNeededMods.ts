import { useState } from "react";
import { importReviewedRepository, inspectRepositorySource } from "../../api/sources";
import { t } from "../../i18n";
import type { ModSummary, NeededMod } from "../../types";
import type { ImportOperationRunner } from "./importOperation";
import type { NeededQuestion } from "./NeededModsDialog";
import { suggestedOptions } from "./sourceOptions";

const cannotAdd = (name: string) => t("No se puede añadir {name}. Mira en su página qué le falta.", { name });

/** Asks for the other mods that one needs, and adds them before it. */
export function useNeededMods({ run, onAdded }: {
  run: ImportOperationRunner;
  onAdded: (mod: ModSummary, options: string[]) => Promise<void>;
}) {
  const [question, setQuestion] = useState<NeededQuestion | null>(null);

  async function ask(title: string, mods: NeededMod[]): Promise<boolean> {
    const accepted = await new Promise<boolean>((answer) => setQuestion({ title, mods, answer }));
    setQuestion(null);
    return accepted;
  }

  async function add({ name, url }: NeededMod, game: string | null) {
    const found = await run((operation) => inspectRepositorySource(url, true, operation));
    const target = found.detectedGame ?? game;
    if (!found.canImport || !target) {
      throw new Error(cannotAdd(name));
    }
    const options = suggestedOptions(found);
    const answers = { game: target, places: [target], options, more: false, profile: null };
    const { importedMod } = await run((operation) => importReviewedRepository(found.token, answers, true, operation));
    if (importedMod) await onAdded(importedMod, options);
  }

  /** Adds a mod with `bring`. If others are missing, they go first and it is tried again. Null when the player says no. */
  async function addWith<Result extends { importedMod: ModSummary | null } | null>(
    game: string | null, bring: () => Promise<Result>,
  ): Promise<Result | null> {
    const result = await bring();
    const mod = result?.importedMod;
    if (!mod?.needed?.length) return result;
    if (!await ask(mod.name, mod.needed)) return null;
    for (const needed of mod.needed) await add(needed, game ?? mod.variants.at(0)?.games.at(0) ?? null);
    const again = await bring();
    // The address of its author can be the one of a mod for another game.
    const missing = again?.importedMod?.needed?.at(0);
    if (missing) throw new Error(cannotAdd(missing.name));
    return again;
  }

  return { question, ask, addWith };
}

export type NeededMods = ReturnType<typeof useNeededMods>;
