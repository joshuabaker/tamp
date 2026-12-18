import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { api } from "./api";
import { displayOrder } from "./format";
import type { Item, Snapshot } from "./types";

interface AppState {
  snapshot: Snapshot | null;
  /** The selected rows' ids, in list order. */
  selected: number[];
  /** Where a Shift-click or Shift-arrow range starts, as in Finder. */
  anchor: number | null;
  /** The row the arrow keys move from: the last one clicked or reached. */
  cursor: number | null;
  /** Selects only this row, or nothing. */
  select: (id: number | null) => void;
  /** ⌘-click: adds the row to the selection, or takes it out. */
  toggle: (id: number) => void;
  /** Shift-click: selects every row from the anchor to this one. */
  extend: (id: number) => void;
  selectAll: () => void;
  setSnapshot: (snapshot: Snapshot) => void;
}

/** Every row's id, in the order the list shows them. */
function listIds(snapshot: Snapshot | null): number[] {
  return displayOrder(snapshot?.items ?? []).map((i) => i.id);
}

/** Puts ids in list order, dropping any that aren't in the list. */
function inListOrder(ids: Iterable<number>, all: number[]): number[] {
  const wanted = new Set(ids);
  return all.filter((id) => wanted.has(id));
}

export const useStore = create<AppState>((set, get) => ({
  snapshot: null,
  selected: [],
  anchor: null,
  cursor: null,
  select: (id) =>
    set({ selected: id === null ? [] : [id], anchor: id, cursor: id }),
  toggle: (id) => {
    const { selected, snapshot } = get();
    const next = selected.includes(id)
      ? selected.filter((s) => s !== id)
      : inListOrder([...selected, id], listIds(snapshot));
    set({ selected: next, anchor: id, cursor: id });
  },
  extend: (id) => {
    const { anchor, snapshot } = get();
    const all = listIds(snapshot);
    const from = all.indexOf(anchor ?? id);
    const to = all.indexOf(id);
    if (to < 0) return;
    if (from < 0) {
      set({ selected: [id], anchor: id, cursor: id });
      return;
    }
    const [lo, hi] = from <= to ? [from, to] : [to, from];
    set({ selected: all.slice(lo, hi + 1), cursor: id });
  },
  selectAll: () => {
    const all = listIds(get().snapshot);
    set({
      selected: all,
      anchor: all[0] ?? null,
      cursor: all[all.length - 1] ?? null,
    });
  },
  setSnapshot: (snapshot) => {
    const { selected, anchor, cursor, snapshot: shown } = get();
    // Snapshots come from several threads and can arrive out of order.
    if (shown && snapshot.seq < shown.seq) return;
    const all = listIds(snapshot);
    const present = (id: number | null) =>
      id !== null && all.includes(id) ? id : null;
    set({
      snapshot,
      // Kept in list order, which reordering can change.
      selected: inListOrder(selected, all),
      anchor: present(anchor),
      cursor: present(cursor),
    });
  },
}));

/** The selected videos, in list order. */
export function selectedItems(): Item[] {
  const { snapshot, selected } = useStore.getState();
  const ids = new Set(selected);
  return displayOrder(snapshot?.items ?? []).filter((i) => ids.has(i.id));
}

/** Loads the app's state and keeps it in sync with the Rust queue. The main
 * window and the Settings window both use it. */
export async function connect(): Promise<() => void> {
  const unlisten = await listen<Snapshot>("state", (event) => {
    useStore.getState().setSnapshot(event.payload);
  });
  useStore.getState().setSnapshot(await api.getState());
  return unlisten;
}
