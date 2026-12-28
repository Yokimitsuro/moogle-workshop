import { FileArchive } from "lucide-react";
import type { ModSummary } from "../../types";
import { RasterImage } from "./RasterImage";
import { useModPresentation } from "./useModPresentation";
import { useVisibleMod } from "./useVisibleMod";

export function ModArtwork({ mod, source }: { mod?: ModSummary; source?: string | null }) {
  const { ref, visible } = useVisibleMod();
  const { data } = useModPresentation(source === undefined ? mod : undefined, false, visible);
  const icon = source === undefined ? data.icon : source;
  return <div className="mod-artwork" ref={ref}>
    {icon ? <RasterImage source={icon} alt="" /> : <FileArchive aria-hidden="true" size={23} />}
  </div>;
}
