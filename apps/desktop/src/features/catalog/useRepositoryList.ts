import { useEffect, useRef, useState } from "react";

/** A list from GitHub. It is asked for when its page opens. */
export function useRepositoryList<List>(fetchList: (refresh: boolean) => Promise<List>) {
  const [list, setList] = useState<List | null>(null);
  const [searching, setSearching] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const mounted = useRef(true);

  async function load(refresh: boolean) {
    setSearching(true);
    setError(null);
    try {
      const found = await fetchList(refresh);
      if (mounted.current) setList(found);
    } catch (reason) {
      if (mounted.current) setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      if (mounted.current) setSearching(false);
    }
  }

  useEffect(() => {
    mounted.current = true;
    void load(false);
    return () => { mounted.current = false; };
  }, []);

  return { list, searching, error, setError, load };
}
