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

/** The entries for a row's right-click menu. Kept apart from the native
 * menu so it can be tested. */
export function rowMenuEntries(item: Item): Entry[] {
  const entries: Entry[] = [
    { id: "open", text: "Open", action: () => api.openItem(item.id) },
  ];
  if (item.status === "failed") {
    entries.push({
      id: "retry",
      text: "Try Again",
      action: () => api.retryItem(item.id),
    });
  }
  if (item.status === "cancelled") {
    entries.push({
      id: "requeue",
      text: "Add to queue",
      action: () => api.requeueItem(item.id),
    });
  }
  if (item.canRedo) {
    entries.push({
      id: "redo",
      text: "Redo",
      action: () => api.redoItem(item.id),
    });
  }
  if (item.status === "waiting" || item.status === "compressing") {
    entries.push({
      id: "cancel",
      text: "Cancel",
      action: () => api.cancelItem(item.id),
    });
  }
  entries.push("separator", {
    id: "remove",
    text: "Remove",
    // A video that's compressing can't be taken out of the list.
    enabled: item.status !== "compressing",
    action: () => {
      const { selectedId, select } = useStore.getState();
      if (selectedId === item.id) select(null);
      api.removeItems([item.id]);
    },
  });
  if (cleanable()) {
    entries.push({
      id: "clean-up",
      text: "Clean up",
      accelerator: "CmdOrCtrl+K",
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
      accelerator: "CmdOrCtrl+K",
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

/** The native right-click menu for a queue row. */
export function showRowMenu(item: Item): Promise<void> {
  return popup(rowMenuEntries(item));
}

/** The native right-click menu for the empty part of the list. */
export function showListMenu(): Promise<void> {
  return popup(listMenuEntries());
}
