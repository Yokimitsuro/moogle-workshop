import { useEffect, useState } from "react";
import { allNews, unseenNews, type News } from "./news";

const storageKey = "moogle-workshop.news.v1";

/** It runs before anything is saved, so a player without settings has just installed the application. */
function loadUnseen(): News[] {
  try {
    const isNewPlayer = !Object.keys(localStorage).some((key) => key.startsWith("moogle-workshop."));
    return unseenNews(localStorage.getItem(storageKey), isNewPlayer);
  } catch { return []; }
}

/** Shows once what an update brings. */
export function useNews() {
  const [shown, setShown] = useState(loadUnseen);

  useEffect(() => {
    if (shown.length > 0) return;
    try { localStorage.setItem(storageKey, String(allNews[0].id)); }
    catch { /* They are shown again the next time. */ }
  }, [shown]);

  return {
    shown: shown.length > 0 ? shown : null,
    show: () => setShown(allNews.slice(0, 1)),
    close: () => setShown([]),
  };
}
