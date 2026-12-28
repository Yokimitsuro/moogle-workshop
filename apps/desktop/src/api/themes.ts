import { invoke } from "@tauri-apps/api/core";
import type { ThemeArt } from "../types";
import { isDesktopRuntime } from "./runtime";

export async function getThemeArt(theme: string, installations: string[] | null): Promise<ThemeArt | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<ThemeArt | null>("get_theme_art", { theme, installations });
}
