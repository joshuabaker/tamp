import { invoke } from "@tauri-apps/api/core";
import type { Settings, Snapshot } from "./types";

// Wrappers for the Tauri commands in src-tauri/src/lib.rs. Each acts on the
// calling window's queue.
export const api = {
  getState: () => invoke<Snapshot>("get_state"),
  addPaths: (paths: string[]) => invoke<void>("add_paths", { paths }),
  chooseFiles: () => invoke<void>("choose_files"),
  /** Resolves false if a compressing video was among them and the person
   * chose not to stop it. */
  removeItems: (ids: number[]) => invoke<boolean>("remove_items", { ids }),
  moveItem: (id: number, before: number | null) =>
    invoke<void>("move_item", { id, before }),
  retryItem: (id: number) => invoke<void>("retry_item", { id }),
  redoItem: (id: number) => invoke<void>("redo_item", { id }),
  cancelItem: (id: number) => invoke<void>("cancel_item", { id }),
  requeueItem: (id: number) => invoke<void>("requeue_item", { id }),
  cleanUp: () => invoke<void>("clean_up"),
  start: () => invoke<void>("start_queue"),
  pause: () => invoke<void>("pause_queue"),
  resume: () => invoke<void>("resume_queue"),
  setSettings: (settings: Settings) =>
    invoke<void>("set_settings", { settings }),
  resetSettings: () => invoke<void>("reset_settings"),
  openSettings: () => invoke<void>("open_settings"),
  openNotificationSettings: () => invoke<void>("open_notification_settings"),
  openItem: (id: number) => invoke<void>("open_item", { id }),
  openItems: (ids: number[], compressed: boolean) =>
    invoke<void>("open_items", { ids, compressed }),
  /** A native pop-up menu over a Settings dropdown (x, y: the button's
   * top-left in the window). The chosen option's index, or null. */
  chooseOption: (args: {
    options: { title: string; subtitle: string | null }[];
    selected: number;
    x: number;
    y: number;
    width: number;
  }) => invoke<number | null>("choose_option", args),
  revealItems: (ids: number[], compressed: boolean) =>
    invoke<void>("reveal_items", { ids, compressed }),
};
