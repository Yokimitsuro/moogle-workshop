/** What is behind the pictures with transparent parts. */
const BEHIND = "#0b0d14";

/** As small as `side` and `letters` say. The quality goes down only when it has to. */
export function toJpeg(image: ImageBitmap, side: number, letters: number): string {
  const { canvas } = draw(image, side);
  let picture = "";
  for (const quality of [0.86, 0.7, 0.5]) {
    picture = canvas.toDataURL("image/jpeg", quality);
    if (picture.length <= letters) break;
  }
  return picture;
}

/** The picture in a canvas, no larger than `side`. */
export function draw(image: ImageBitmap, side: number): CanvasRenderingContext2D {
  const scale = Math.min(1, side / Math.max(image.width, image.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(image.width * scale));
  canvas.height = Math.max(1, Math.round(image.height * scale));
  const context = canvas.getContext("2d");
  if (!context) throw new Error("The picture cannot be drawn");
  context.imageSmoothingQuality = "high";
  context.fillStyle = BEHIND;
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  return context;
}
