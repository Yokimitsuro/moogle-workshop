import { toJpeg } from "../../shared/jpeg";

/** The server does not accept larger ones. */
const MAX_LETTERS = 900_000;
/** The letters of the game can still be read in the first one. */
const SIDES = [1600, 1100, 700];

/** Prepares a picture to be sent. What its file says of the place and the camera is left out. */
export async function readReportPicture(file: Blob): Promise<string> {
  const image = await createImageBitmap(file);
  try {
    let picture = "";
    for (const side of SIDES) {
      picture = toJpeg(image, side, MAX_LETTERS);
      if (picture.length <= MAX_LETTERS) break;
    }
    return picture;
  } finally {
    image.close();
  }
}
