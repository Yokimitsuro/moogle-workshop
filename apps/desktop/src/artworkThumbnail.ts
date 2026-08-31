/** Cache display-sized icons, not megabytes of full-resolution artwork per mod. */
export function thumbnailSize(width: number, height: number): [number, number] | null {
  if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width < 1 || height < 1 ||
    width > 8192 || height > 8192 || width * height > 8_000_000) return null;
  const scale = Math.min(1, 128 / width, 128 / height);
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

export function artworkThumbnail(source: string | null): Promise<string | null> {
  if (!source || source.length > 3 * 1024 * 1024 || !/^data:image\/(?:png|jpeg|webp);base64,/.test(source)) {
    return Promise.resolve(null);
  }
  return new Promise((resolve) => {
    const img = new Image();
    let finished = false;
    const finish = (value: string | null) => {
      if (finished) return;
      finished = true;
      clearTimeout(timeout);
      img.onload = null;
      img.onerror = null;
      img.src = "";
      resolve(value);
    };
    const timeout = window.setTimeout(() => finish(null), 8000);
    img.onerror = () => finish(null);
    img.onload = () => {
      try {
        const size = thumbnailSize(img.naturalWidth, img.naturalHeight);
        if (!size) { finish(null); return; }
        const canvas = document.createElement("canvas");
        [canvas.width, canvas.height] = size;
        const context = canvas.getContext("2d");
        if (!context) { finish(null); return; }
        context.imageSmoothingEnabled = true;
        context.imageSmoothingQuality = "high";
        context.drawImage(img, 0, 0, ...size);
        finish(canvas.toDataURL("image/png"));
      } catch { finish(null); }
    };
    img.src = source;
  });
}
