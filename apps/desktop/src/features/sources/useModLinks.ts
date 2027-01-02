import { useEffect, useState } from "react";
import { followModLinks } from "../../api/links";
import type { SourceImport } from "./useSourceImport";

/** Shows the mod of a link, as if it was chosen in the catalog. It waits for the one that is being added. */
export function useModLinks({ working, addFromCatalog }: Pick<SourceImport, "working" | "addFromCatalog">) {
  const [linked, setLinked] = useState<string | null>(null);

  useEffect(() => followModLinks(setLinked), []);

  useEffect(() => {
    if (!linked || working) return;
    setLinked(null);
    addFromCatalog({ repository: linked, games: [] });
  }, [linked, working, addFromCatalog]);
}
