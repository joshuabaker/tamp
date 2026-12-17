import { Menu, PredefinedMenuItem } from "@tauri-apps/api/menu";
import { api } from "./api";
import { canCleanUp } from "./format";
import { useStore } from "./store";
import type { Item } from "./types";

type Entry =
  | {
      id: string;
      text: string;
      enabled?: boolean;
      /** Shown beside the item, e.g. "CmdOrCtrl+O". */
      accelerator?: string;
      action: () => void;
    }
  | "separator";

function cleanable(): boolean {
  return canCleanUp(useStore.getState().snapshot?.items ?? []);
}

/** Removes these videos and selects the row after them. If one is
 * compressing, Tamp first asks whether to stop it. */
export async function removeVideos(items: Item[]): Promise<void> {
  if (items.length === 0) return;
  const gone = new Set(items.map((i) => i.id));
  const ids = useStore.getState().snapshot?.items.map((i) => i.id) ?? [];
  const positions = [...gone].map((id) => ids.indexOf(id));
  const after = ids
    .slice(Math.max(...positions) + 1)
    .find((id) => !gone.has(id));
  const before = ids
    .slice(0, Math.max(0, Math.min(...positions)))
    .reverse()
    .find((id) => !gone.has(id));
  if (await api.removeItems([...gone])) {
    useStore.getState().select(after ?? before ?? null);
  }
}

/** Opens each video in its default app. */
export function openVideos(items: Item[]): void {
  for (const item of items) api.openItem(item.id);
}

/** The entries for the right-click menu of one row, or of several selected
 * rows. Each action applies to the videos it suits. Kept apart from the
 * native menu so it can be tested. */
export function rowMenuEntries(items: Item[]): Entry[] {
  const where = (test: (i: Item) => boolean) => items.filter(test);
  const failed = where((i) => i.status === "failed");
  const cancelled = where((i) => i.status === "cancelled");
  const redoable = where((i) => i.canRedo);
  const cancellable = where(
    (i) => i.status === "waiting" || i.status === "compressing",
  );
  const compressed = where((i) => i.outcome?.kind === "done");
  // Replacing the original leaves one file, which is the compressed one.
  const originals = where(
    (i) => !(i.outcome?.kind === "done" && i.outcome.replacedOriginal),
  );
  const entries: Entry[] = [
    { id: "open", text: "Open", action: () => openVideos(items) },
  ];
  const both = originals.length > 0 && compressed.length > 0;
  if (originals.length > 0) {
    entries.push({
      id: "show-original",
      text: both ? "Show Original in Finder" : "Show in Finder",
      action: () =>
        api.revealItems(
          originals.map((i) => i.id),
          false,
        ),
    });
  }
  if (compressed.length > 0) {
    entries.push({
      id: "show-compressed",
      text: both ? "Show Compressed in Finder" : "Show in Finder",
      action: () =>
        api.revealItems(
          compressed.map((i) => i.id),
          true,
        ),
    });
  }
  if (failed.length > 0) {
    entries.push({
      id: "retry",
      text: "Try Again",
      action: () => {
        for (const i of failed) api.retryItem(i.id);
      },
    });
  }
  if (cancelled.length > 0) {
    entries.push({
      id: "requeue",
      text: "Add to queue",
      action: () => {
        for (const i of cancelled) api.requeueItem(i.id);
      },
    });
  }
  if (redoable.length > 0) {
    entries.push({
      id: "redo",
      text: "Redo",
      action: () => {
        for (const i of redoable) api.redoItem(i.id);
      },
    });
  }
  if (cancellable.length > 0) {
    entries.push({
      id: "cancel",
      text: "Cancel",
      action: () => {
        for (const i of cancellable) api.cancelItem(i.id);
      },
    });
  }
  entries.push("separator", {
    id: "remove",
    text: items.length > 1 ? `Remove ${items.length} videos` : "Remove",
    accelerator: "Backspace",
    action: () => removeVideos(items),
  });
  if (cleanable()) {
    entries.push({
      id: "clean-up",
      text: "Clean up",
      accelerator: "CmdOrCtrl+Shift+Backspace",
      action: () => api.cleanUp(),
    });
  }
  return entries;
}

/** The entries for a right-click on the list background. */
export function listMenuEntries(): Entry[] {
  const entries: Entry[] = [
    {
      id: "add",
      text: "Add videos…",
      accelerator: "CmdOrCtrl+O",
      action: () => api.chooseFiles(),
    },
  ];
  if (cleanable()) {
    entries.push({
      id: "clean-up",
      text: "Clean up",
      accelerator: "CmdOrCtrl+Shift+Backspace",
      action: () => api.cleanUp(),
    });
  }
  return entries;
}

async function popup(entries: Entry[]): Promise<void> {
  if (entries.length === 0) return;
  const items = await Promise.all(
    entries.map((e) =>
      e === "separator"
        ? PredefinedMenuItem.new({ item: "Separator" })
        : Promise.resolve(e),
    ),
  );
  const menu = await Menu.new({ items });
  await menu.popup();
}

/** The native right-click menu for one or more selected rows. */
export function showRowMenu(items: Item[]): Promise<void> {
  return popup(rowMenuEntries(items));
}

/** The native right-click menu for the empty part of the list. */
export function showListMenu(): Promise<void> {
  return popup(listMenuEntries());
}
