// Shrinks a picked photo into a small square avatar before upload, so phones' 12-megapixel
// photos fit the server's 512 KB limit and every avatar has the same shape.

/** Side of the stored avatar, in pixels (sharp at 3× for an 80-point circle). */
export const AVATAR_SIDE = 256;

/** The centred square of a `width` × `height` image: the part an avatar keeps. */
export function centredSquare(width: number, height: number): { x: number; y: number; side: number } {
  const side = Math.min(width, height);
  return { x: Math.round((width - side) / 2), y: Math.round((height - side) / 2), side };
}

/** Decodes `file`, crops its centre and encodes a WebP (JPEG where WebP encoding is missing). */
export async function avatarFromFile(file: Blob): Promise<Blob> {
  const bitmap = await createImageBitmap(file, { imageOrientation: "from-image" });
  const { x, y, side } = centredSquare(bitmap.width, bitmap.height);
  const canvas = document.createElement("canvas");
  canvas.width = AVATAR_SIDE;
  canvas.height = AVATAR_SIDE;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2d canvas");
  context.drawImage(bitmap, x, y, side, side, 0, 0, AVATAR_SIDE, AVATAR_SIDE);
  bitmap.close();
  const encode = (type: string) => new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, type, 0.86));
  const webp = await encode("image/webp");
  // Safari before 18 answers PNG for an unknown type; JPEG is far smaller than that PNG.
  const blob = webp?.type === "image/webp" ? webp : await encode("image/jpeg");
  if (!blob) throw new Error("could not encode the avatar");
  return blob;
}
