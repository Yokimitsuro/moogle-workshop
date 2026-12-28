import { useState } from "react";
import { FileArchive } from "lucide-react";

/** Shows embedded pictures only; anything else becomes an icon. */
export function RasterImage({ source, alt, className }: { source: string; alt: string; className?: string }) {
  const [failedSource, setFailedSource] = useState<string | null>(null);
  if (failedSource === source || !/^data:image\/(?:png|jpeg|webp);base64,/.test(source)) return <FileArchive aria-hidden="true" size={24} />;
  return <img className={className} src={source} alt={alt} loading="lazy" decoding="async" onError={() => setFailedSource(source)} />;
}
