export type ActiveView = "library" | "catalog" | "source" | "create" | "mods" | "profiles" | "settings";

const views = new Set<ActiveView>([
  "library",
  "catalog",
  "source",
  "create",
  "mods",
  "profiles",
  "settings",
]);

export function parseActiveView(value: string | null): ActiveView {
  return value && views.has(value as ActiveView)
    ? (value as ActiveView)
    : "library";
}
