import { startDrag } from "@crabnebula/tauri-plugin-drag";
import type { Item } from "./types";

/** A 1×1 transparent PNG, the drag image when a video has no thumbnail. */
const BLANK =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

/** The compressed files of the finished videos among `items`. */
export function compressedFiles(items: Item[]): string[] {
  return items.flatMap((i) =>
    i.status === "done" && i.outcome?.kind === "done" ? [i.outcome.output] : [],
  );
}

/** Drags the compressed files of these videos out of Tamp, as if they were
 * dragged from Finder. `from` is the row the drag started on; its thumbnail
 * is the drag image. */
export function dragOut(items: Item[], from: Item): void {
  const files = compressedFiles(items);
  if (files.length === 0) return;
  startDrag({ item: files, icon: from.thumbnail ?? BLANK }).catch(() => {});
}
