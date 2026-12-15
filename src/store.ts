import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { api } from "./api";
import type { Snapshot } from "./types";

interface AppState {
  snapshot: Snapshot | null;
  selectedId: number | null;
  select: (id: number | null) => void;
  setSnapshot: (snapshot: Snapshot) => void;
}

export const useStore = create<AppState>((set, get) => ({
  snapshot: null,
  selectedId: null,
  select: (id) => set({ selectedId: id }),
  setSnapshot: (snapshot) => {
    const { selectedId, snapshot: shown } = get();
    // Snapshots come from several threads and can arrive out of order.
    if (shown && snapshot.seq < shown.seq) return;
    const stillThere =
      selectedId !== null && snapshot.items.some((i) => i.id === selectedId);
    set({ snapshot, selectedId: stillThere ? selectedId : null });
  },
}));

/** Loads the app's state and keeps it in sync with the Rust queue. The main
 * window and the Settings window both use it. */
export async function connect(): Promise<() => void> {
  const unlisten = await listen<Snapshot>("state", (event) => {
    useStore.getState().setSnapshot(event.payload);
  });
  useStore.getState().setSnapshot(await api.getState());
  return unlisten;
}
