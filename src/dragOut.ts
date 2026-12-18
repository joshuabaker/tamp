import { startDrag } from "@crabnebula/tauri-plugin-drag";
import { shownPath } from "./format";
import type { Item } from "./types";

/** A 1×1 transparent PNG, the drag image when a video has no thumbnail. */
const BLANK =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

/** The file each video's row shows: the new file once done, otherwise the
 * original. */
export function shownFiles(items: Item[]): string[] {
  return items.map(shownPath);
}

/** Drags these videos' files out of Tamp, as if they were dragged from
 * Finder: the new file for a done video, the original otherwise. `from` is
 * the row the drag started on; its thumbnail is the drag image. */
export function dragOut(items: Item[], from: Item): void {
  const files = shownFiles(items);
  if (files.length === 0) return;
  startDrag({ item: files, icon: from.thumbnail ?? BLANK }).catch(() => {});
}
