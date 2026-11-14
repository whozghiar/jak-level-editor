// The pictures of the textures, read once from the engine (a few at a time: the palette reads a
// level's file for all its textures), as data URLs: the Textures window's grid, the inspector's
// thumbnails.

import { fetchBytes } from "../render/engine";
import { parseTexture } from "../render/protocol";

const images = new Map<string, Promise<string | null>>();
let running = 0;
const waiting: (() => void)[] = [];
async function slot<T>(work: () => Promise<T>): Promise<T> {
  if (running >= 6) await new Promise<void>((r) => waiting.push(r));
  running++;
  try {
    return await work();
  } finally {
    running--;
    waiting.shift()?.();
  }
}

/** The picture at the engine's `path` (texture/<index>, palette?...), kept under `key`. */
export function textureImage(
  path: string,
  key: string,
): Promise<string | null> {
  let p = images.get(key);
  if (!p) {
    p = slot(async () => {
      try {
        const t = parseTexture(await fetchBytes(path));
        const c = document.createElement("canvas");
        [c.width, c.height] = [t.width, t.height];
        const ctx = c.getContext("2d")!;
        const img = ctx.createImageData(t.width, t.height);
        img.data.set(t.rgba);
        ctx.putImageData(img, 0, 0);
        return c.toDataURL();
      } catch {
        images.delete(key); // asked again later
        return null;
      }
    });
    images.set(key, p);
  }
  return p;
}

/** A texture of the document (its index), as materials_info gives it. */
export const documentTexture = (x: {
  index: number;
  name: string;
  width: number;
  height: number;
}) =>
  textureImage(
    `texture/${x.index}`,
    `doc:${x.index}:${x.name}:${x.width}x${x.height}`,
  );
