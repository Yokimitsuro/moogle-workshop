import type { ListedRepository } from "./catalog";

export interface ToolCatalog {
  tools: ListedRepository[];
  complete: boolean;
}

export interface ToolDetails {
  icon: string | null;
  title: string | null;
  description: string | null;
  /** A tool without a `tool.yml` only has its page. */
  availability: "installable" | "page" | "otherSystem" | "damaged";
  /** What its author has to correct in the `tool.yml`. */
  problem: string | null;
}

export interface InstalledTool {
  /** `Owner/Name` on GitHub. */
  repository: string;
  version: string;
  title: string;
  description: string | null;
  games: string[];
  icon: string | null;
  /** Without a known program, only its folder can be opened. */
  opens: boolean;
}
