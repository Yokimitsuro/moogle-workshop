import { fromHsl, toHsl } from "./colors";
import type { CustomTheme } from "./customTheme";

/** Enough for a large screen, and small enough to be kept with the settings. */
const MAX_SIDE = 1920;
const MAX_LETTERS = 2_000_000;
/** A game has less room, and there are many. */
const MAX_GAME_SIDE = 960;
const MAX_GAME_LETTERS = 220_000;
const SAMPLE_SIDE = 64;
/** What is behind the pictures with transparent parts. */
const BEHIND = "#0b0d14";

const BUCKETS = 36;
const GRAY = { accent: "#c3cbd8", glow: "#8d97a8" };

/** The color that stands out most in some pixels, and another one that goes with it. */
export function mainColors(pixels: Uint8ClampedArray): Pick<CustomTheme, "accent" | "glow"> {
  const weights = new Array<number>(BUCKETS).fill(0);
  const saturations = new Array<number>(BUCKETS).fill(0);
  for (let at = 0; at < pixels.length; at += 4) {
    const [r, g, b] = pixels.slice(at, at + 3);
    const strongest = Math.max(r, g, b);
    if (strongest === 0) continue;
    const vivid = (strongest - Math.min(r, g, b)) / strongest;
    const { hue } = toHsl("#" + [r, g, b].map((value) => value.toString(16).padStart(2, "0")).join(""));
    const bucket = Math.floor(hue / 360 * BUCKETS) % BUCKETS;
    // Grays and shadows say little about the picture.
    const weight = vivid * vivid * strongest / 255;
    weights[bucket] += weight;
    saturations[bucket] += weight * vivid;
  }
  const around = (list: number[], at: number) =>
    list[at] + (list[(at + 1) % BUCKETS] + list[(at + BUCKETS - 1) % BUCKETS]) / 2;
  const distance = (a: number, b: number) => Math.min(Math.abs(a - b), BUCKETS - Math.abs(a - b));
  const order = weights.map((_, bucket) => bucket).sort((a, b) => around(weights, b) - around(weights, a));
  const [main] = order;
  if (around(weights, main) < pixels.length / 4 * 0.01) return GRAY;
  const second = order.find((bucket) =>
    distance(bucket, main) >= 4 && around(weights, bucket) > around(weights, main) * 0.12) ?? main;
  const color = (bucket: number, lightness: number) => fromHsl({
    hue: (bucket + 0.5) * 360 / BUCKETS,
    saturation: Math.min(0.9, Math.max(0.4, around(saturations, bucket) / around(weights, bucket))),
    lightness,
  });
  return { accent: color(main, 0.7), glow: color(second, 0.6) };
}

/** A gray as light as the brightest places. A few bright points do not count. */
export function brightness(pixels: Uint8ClampedArray): string {
  const values: number[] = [];
  for (let at = 0; at < pixels.length; at += 4) {
    values.push(0.2126 * pixels[at] + 0.7152 * pixels[at + 1] + 0.0722 * pixels[at + 2]);
  }
  const light = values.sort((a, b) => a - b)[Math.floor((values.length - 1) * 0.97)];
  return fromHsl({ hue: 0, saturation: 0, lightness: light / 255 });
}

/** Prepares a file of the player as the picture of a theme. Fails if it is not a picture. */
export async function readPicture(file: Blob): Promise<Omit<CustomTheme, "wide">> {
  const image = await createImageBitmap(file);
  try {
    const sample = draw(image, SAMPLE_SIDE);
    const pixels = sample.getImageData(0, 0, sample.canvas.width, sample.canvas.height).data;
    const picture = toJpeg(image, MAX_SIDE, MAX_LETTERS);
    return { picture, ...mainColors(pixels), light: brightness(pixels), ratio: image.width / image.height };
  } finally {
    image.close();
  }
}

/** Prepares a file of the player as the picture of a game. Fails if it is not a picture. */
export async function readGamePicture(file: Blob): Promise<string> {
  const image = await createImageBitmap(file);
  try {
    return toJpeg(image, MAX_GAME_SIDE, MAX_GAME_LETTERS);
  } finally {
    image.close();
  }
}

function toJpeg(image: ImageBitmap, side: number, letters: number): string {
  const { canvas } = draw(image, side);
  let picture = "";
  for (const quality of [0.86, 0.7, 0.5]) {
    picture = canvas.toDataURL("image/jpeg", quality);
    if (picture.length <= letters) break;
  }
  return picture;
}

function draw(image: ImageBitmap, side: number): CanvasRenderingContext2D {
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
