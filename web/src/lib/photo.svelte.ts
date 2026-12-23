// A recipe photo on its way to meely serve.

/** The longest side a photo is sent at: sharp on any phone, and a few
 *  hundred kilobytes rather than a camera's many megabytes. */
const LONGEST = 1600;

/** `file` as a JPEG no longer than LONGEST on either side, so a phone's HEIC
 *  or a huge camera file never reaches the server. Throws when the browser
 *  cannot read it as an image. */
export async function shrink(file: Blob): Promise<Blob> {
  const image = await createImageBitmap(file, { imageOrientation: "from-image" });
  const scale = Math.min(1, LONGEST / Math.max(image.width, image.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(image.width * scale);
  canvas.height = Math.round(image.height * scale);
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2d canvas");
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  image.close();
  const jpeg = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/jpeg", 0.85));
  if (!jpeg) throw new Error("the canvas made no JPEG");
  return jpeg;
}

/** A photo whose recipe saved but which did not upload, kept so the recipe
 *  page can say so and try it again. */
export const unsent = $state<{ recipe: number | null; photo: Blob | null; why: string }>({
  recipe: null,
  photo: null,
  why: "",
});
