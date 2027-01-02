import { useEffect, useRef } from "react";
import { explainError } from "./nativeErrors";

/** An error at the top of a page. The page goes up to it, because the button can be far below. */
export function PageError({ error }: { error: string }) {
  const text = useRef<HTMLParagraphElement>(null);
  useEffect(() => { text.current?.scrollIntoView({ block: "center" }); }, [error]);
  return <p className="source-error" role="alert" ref={text}>{explainError(error)}</p>;
}
