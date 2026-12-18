import type { Item, Settings, Snapshot } from "../types";

export const settings: Settings = {
  quality: "balanced",
  customVmaf: 95,
  skipBelow: 10,
  skipCustom: false,
  customSkipPercent: 10,
  customSkipMb: 0,
  encoderSpeed: "fast",
  saveTo: "nextToOriginal",
  outputPattern: "{path}/{filename}.tamp.{ext}",
  subfolders: "ask",
  startAutomatically: false,
  keepAwake: true,
  checkUpdates: true,
  notify: true,
};

export function item(id: number, patch: Partial<Item> = {}): Item {
  return {
    id,
    path: `/Videos/clip${id}.mov`,
    name: `clip${id}.mov`,
    size: 2_300_000_000,
    status: "waiting",
    stage: null,
    progress: 0,
    attempt: null,
    etaSeconds: null,
    info: null,
    thumbnail: null,
    estimate: null,
    outcome: null,
    notes: [],
    error: null,
    canRedo: false,
    ...patch,
  };
}

export function done(id: number, newSize: number): Item {
  return item(id, {
    status: "done",
    outcome: {
      kind: "done",
      output: `/Videos/clip${id}.tamp.mov`,
      size: newSize,
      savingPercent: 51,
      vmafLow: 95.2,
      vmafMean: 97.1,
      crf: 22,
      replacedOriginal: false,
    },
  });
}

/** Each fixture snapshot is newer than the last, like the real ones. */
let seq = 0;

export function snapshot(patch: Partial<Snapshot> = {}): Snapshot {
  return {
    seq: ++seq,
    items: [],
    settings,
    running: false,
    paused: false,
    scanning: false,
    prompt: null,
    toolsError: null,
    notifications: "allowed",
    ...patch,
  };
}
