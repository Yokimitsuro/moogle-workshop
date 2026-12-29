import { Puzzle } from "lucide-react";

/** The picture of the mods that do not have one. It uses the colours of the theme. */
export function DefaultModIcon() {
  return <span className="default-mod-icon"><Puzzle aria-hidden="true" /></span>;
}
