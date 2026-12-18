// Mirrors the serde types in src-tauri/src (queue.rs, settings.rs, probe.rs,
// pipeline.rs, search.rs). Keep the two in sync.

export type Quality =
  | "smallest"
  | "balanced"
  | "visuallyLossless"
  | "archival"
  | "custom";
export type OutputMode = "nextToOriginal" | "replaceOriginal" | "custom";
export type FolderHandling = "ask" | "includeSubfolders" | "thisFolderOnly";

/** x265 presets, fastest first. */
export type EncoderSpeed =
  | "ultrafast"
  | "superfast"
  | "veryfast"
  | "faster"
  | "fast"
  | "medium"
  | "slow"
  | "slower"
  | "veryslow"
  | "placebo";

export interface Settings {
  quality: Quality;
  /** VMAF target when quality is "custom", 70–99. */
  customVmaf: number;
  /** Skip when the predicted saving is below this percent. 0 never skips. */
  skipBelow: number;
  /** Use the custom thresholds below instead of skipBelow. */
  skipCustom: boolean;
  /** Custom: skip when the predicted saving is below this percent. */
  customSkipPercent: number;
  /** Custom: skip when the predicted saving is below this many MB. */
  customSkipMb: number;
  encoderSpeed: EncoderSpeed;
  saveTo: OutputMode;
  /** Where Custom saves, using {path}, {filename} and {ext}. */
  outputPattern: string;
  subfolders: FolderHandling;
  /** Start compressing as soon as videos are added (no Compress button). */
  startAutomatically: boolean;
  keepAwake: boolean;
  notify: boolean;
  /** Look for new versions at launch and once a day. */
  checkUpdates: boolean;
}

export type Hdr =
  | { kind: "sdr" }
  | { kind: "hlg" }
  | { kind: "pq" }
  | { kind: "dolbyVision"; profile: number; compatibility: number };

export interface MediaInfo {
  container: "mp4" | "mov" | "m4v";
  size: number;
  duration: number;
  codec: string;
  width: number;
  height: number;
  fps: number;
  hdr: Hdr;
}

export interface Estimate {
  crf: number;
  score: number;
  metTarget: boolean;
  size: number;
  savingPercent: number;
}

export type SkipReason =
  | {
      kind: "tooSmall";
      savingPercent: number;
      /** Bytes the new file would have saved. */
      saved: number;
      minSaving: { percent: number; bytes: number };
    }
  | { kind: "noSaving"; size: number; original: number }
  | { kind: "outputExists"; path: string };

export type Outcome =
  | {
      kind: "done";
      output: string;
      size: number;
      savingPercent: number;
      vmafLow: number;
      vmafMean: number;
      crf: number;
      replacedOriginal: boolean;
    }
  | { kind: "skipped"; reason: SkipReason };

export type Status =
  | "waiting"
  | "compressing"
  | "done"
  | "skipped"
  | "failed"
  | "cancelled";

export type Stage = "analysing" | "searchingQuality" | "encoding" | "verifying";

export interface Item {
  id: number;
  path: string;
  name: string;
  size: number;
  status: Status;
  stage: Stage | null;
  progress: number;
  /** [current search step, most steps] while checking quality. */
  attempt: [number, number] | null;
  etaSeconds: number | null;
  info: MediaInfo | null;
  thumbnail: string | null;
  estimate: Estimate | null;
  outcome: Outcome | null;
  notes: string[];
  error: string | null;
  /** Done, and the settings have changed since it ran. */
  canRedo: boolean;
}

/** "Include subfolders?" being asked in a native alert. */
export interface FolderPrompt {
  folder: string;
  remaining: number;
}

export interface Snapshot {
  /** Rises with every snapshot; older ones arriving late are ignored. */
  seq: number;
  items: Item[];
  settings: Settings;
  running: boolean;
  paused: boolean;
  scanning: boolean;
  prompt: FolderPrompt | null;
  toolsError: string | null;
  /** Whether macOS lets Tamp show notifications. */
  notifications: "unknown" | "notDetermined" | "denied" | "allowed";
}
