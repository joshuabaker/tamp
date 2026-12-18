import type {
  EncoderSpeed,
  Item,
  OutputMode,
  Quality,
  Snapshot,
  Status,
} from "./types";

export function formatBytes(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(2)} GB`;
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return `${Math.max(1, Math.round(bytes / 1e3))} KB`;
}

export function formatPercent(value: number): string {
  return `${Math.round(value)}%`;
}

/** "9 minutes", "1 minute", "1 hour 20 minutes", "less than a minute". */
export function formatDuration(seconds: number): string {
  const minutes = Math.max(0, Math.round(seconds / 60));
  if (minutes < 1) return "less than a minute";
  if (minutes < 60) return `${minutes} ${minutes === 1 ? "minute" : "minutes"}`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  const h = `${hours} ${hours === 1 ? "hour" : "hours"}`;
  return rest === 0 ? h : `${h} ${rest} ${rest === 1 ? "minute" : "minutes"}`;
}

export function capitalise(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export interface Option<T> {
  value: T;
  name: string;
  description?: string;
}

export const qualityOptions: Option<Quality>[] = [
  {
    value: "smallest",
    name: "Smallest",
    description:
      "Softer up close, especially skies and shadows. Fine for watching on a phone (VMAF 85).",
  },
  {
    value: "balanced",
    name: "Balanced",
    description: "Small differences only if compared side by side (VMAF 91).",
  },
  {
    value: "visuallyLossless",
    name: "Visually lossless",
    description: "Looks the same as the original, in bigger files (VMAF 95).",
  },
  {
    value: "archival",
    name: "Archival",
    description:
      "Close to identical frame by frame. Files shrink less (VMAF 98).",
  },
  {
    value: "custom",
    name: "Custom",
    description: "Set your own VMAF target.",
  },
];

export const skipOptions: Option<number | "custom">[] = [
  { value: 5, name: "Less than 5%" },
  { value: 10, name: "Less than 10%" },
  { value: 20, name: "Less than 20%" },
  { value: 30, name: "Less than 30%" },
  {
    value: "custom",
    name: "Custom",
    description: "Set your own percentage and size.",
  },
  { value: 0, name: "Never skip" },
];

export const speedOptions: Option<EncoderSpeed>[] = [
  {
    value: "ultrafast",
    name: "Ultrafast",
    description: "Fastest, with much bigger files.",
  },
  { value: "superfast", name: "Superfast", description: "Much bigger files." },
  { value: "veryfast", name: "Very Fast", description: "Bigger files." },
  { value: "faster", name: "Faster", description: "Somewhat bigger files." },
  {
    value: "fast",
    name: "Fast",
    description: "A good balance of time and size.",
  },
  {
    value: "medium",
    name: "Medium",
    description: "Slightly smaller files, slower.",
  },
  {
    value: "slow",
    name: "Slow",
    description: "Smaller files, about twice as long.",
  },
  {
    value: "slower",
    name: "Slower",
    description: "Barely smaller files, much longer.",
  },
  {
    value: "veryslow",
    name: "Very Slow",
    description: "Barely smaller files, many times longer.",
  },
  {
    value: "placebo",
    name: "Placebo",
    description: "No real gain over Very Slow. Extremely slow.",
  },
];

export const DEFAULT_PATTERN = "{path}/{filename}.tamp.{ext}";

export const saveOptions: Option<OutputMode>[] = [
  {
    value: "nextToOriginal",
    name: "Next to the original",
    description: "Saved in the same folder, as filename.tamp.ext.",
  },
  {
    value: "replaceOriginal",
    name: "Replace the original",
    description:
      "The original moves to the Trash once the new file has been checked.",
  },
  {
    value: "custom",
    name: "Custom",
    description: "Choose the folder and name with a path pattern.",
  },
];

export const subfolderOptions: Option<
  "ask" | "includeSubfolders" | "thisFolderOnly"
>[] = [
  {
    value: "ask",
    name: "Ask each time",
    description: "Asks when a folder you add has folders inside it.",
  },
  {
    value: "includeSubfolders",
    name: "Always include",
    description: "Adds videos from every folder inside.",
  },
  {
    value: "thisFolderOnly",
    name: "Top folder only",
    description: "Ignores the folders inside.",
  },
];

function saved(item: Item): number {
  return item.outcome?.kind === "done"
    ? Math.max(0, item.size - item.outcome.size)
    : 0;
}

/** Short reasons for the long Failed text, keyed by the start of the full
 * sentence the queue reports (`Error::user_message` in error.rs). */
const FAILED_REASONS: [string, string][] = [
  ["This file isn’t a complete video", "incomplete or damaged"],
  ["This file isn't a complete video", "incomplete or damaged"],
  ["This file has no video in it", "no video in it"],
  ["Tamp doesn't have permission", "no permission"],
  ["Tamp doesn’t have permission", "no permission"],
  ["There isn't enough space", "disk full"],
  ["There isn’t enough space", "disk full"],
  ["The video couldn't be found", "file not found"],
  ["The video couldn’t be found", "file not found"],
  ["This copy of Tamp is missing", "reinstall Tamp"],
  ["Couldn't move the original to the Trash", "couldn’t trash the original"],
  ["Tamp couldn't save to the folder", "couldn’t save there"],
  ["The path pattern", "check the save path"],
];

/** A few words on why a video failed, for the long status text. */
export function failedReason(error: string | null): string {
  if (!error) return "couldn’t compress";
  return (
    FAILED_REASONS.find(([start]) => error.startsWith(start))?.[1] ??
    "couldn’t compress"
  );
}

function shortDuration(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest === 0 ? `${hours} hr` : `${hours} hr ${rest} min`;
}

/** A row's status text: `short` for medium windows, `long` for wide ones
 * and the row's tooltip. */
export function statusText(item: Item): { short: string; long: string } {
  const same = (text: string) => ({ short: text, long: text });
  switch (item.status) {
    case "waiting":
      return same("Waiting");
    case "compressing": {
      if (item.stage === "searchingQuality" || item.stage === "analysing") {
        const [step, of] = item.attempt ?? [1, 7];
        return {
          short: "Checking",
          long:
            item.stage === "analysing"
              ? "Checking quality"
              : `Checking quality · test ${step} of ${of}`,
        };
      }
      const pct = formatPercent(item.progress * 100);
      if (item.etaSeconds === null) {
        return {
          short: item.stage === "verifying" ? "Checking" : pct,
          long:
            item.stage === "verifying"
              ? `Checking the new file · ${pct}`
              : `Encoding · ${pct}`,
        };
      }
      const left = `${shortDuration(item.etaSeconds)} left`;
      return { short: left, long: `${pct} · ${left}` };
    }
    case "done": {
      const amount = `${formatBytes(saved(item))} saved`;
      if (item.outcome?.kind !== "done") return same(amount);
      const pct = item.outcome.savingPercent;
      return {
        short: amount,
        long: `${amount} (${pct < 1 ? "less than 1%" : formatPercent(pct)})`,
      };
    }
    case "skipped": {
      const reason =
        item.outcome?.kind === "skipped" ? item.outcome.reason : null;
      let why: string | null = null;
      if (reason?.kind === "tooSmall") {
        // Name whichever minimum it missed: the percentage or the size.
        why =
          Math.round(reason.savingPercent) <= 0
            ? "no smaller"
            : reason.savingPercent < reason.minSaving.percent
              ? `would only save ${formatPercent(reason.savingPercent)}`
              : `would only save ${formatBytes(reason.saved)}`;
      } else if (reason?.kind === "noSaving") {
        why = "no smaller";
      } else if (reason?.kind === "outputExists") {
        why = "already compressed";
      }
      return { short: "Skipped", long: why ? `Skipped (${why})` : "Skipped" };
    }
    case "failed":
      return { short: "Failed", long: `Failed (${failedReason(item.error)})` };
    case "cancelled":
      return same("Cancelled");
  }
}

/** Which status text a row shows, given the room between the end of its
 * name and its status icon: the long text if it fits, else the short one,
 * else none (the icon and the row's tooltip still say it). */
export function fitStatus(
  room: number,
  longWidth: number,
  shortWidth: number,
): "long" | "short" | "none" {
  if (longWidth <= room) return "long";
  if (shortWidth <= room) return "short";
  return "none";
}

/** `text` shortened in the middle to fit `room`, as Finder does:
 * "A-much-long…export-2026.mp4". Keeps the start and the end (with the
 * extension), the end getting the extra character. Unchanged if it fits. */
export function middleEllipsis(
  text: string,
  room: number,
  width: (text: string) => number,
): string {
  if (width(text) <= room) return text;
  const chars = Array.from(text);
  const cut = (keep: number) => {
    const head = Math.floor(keep / 2);
    return `${chars.slice(0, head).join("")}…${chars.slice(chars.length - (keep - head)).join("")}`;
  };
  // The most characters that fit, by binary search.
  let lo = 0;
  let hi = chars.length - 1;
  while (lo < hi) {
    const mid = Math.ceil((lo + hi) / 2);
    if (width(cut(mid)) <= room) lo = mid;
    else hi = mid - 1;
  }
  return cut(lo);
}

/** The file a row shows: the new file once a video is done, otherwise the
 * original. */
export function shownPath(item: Item): string {
  return item.outcome?.kind === "done" ? item.outcome.output : item.path;
}

export function shownName(item: Item): string {
  return shownPath(item).split("/").pop() ?? item.name;
}

const FINISHED: Status[] = ["done", "skipped", "failed", "cancelled"];

/** The list as shown: finished videos, then the one compressing, then the
 * waiting ones in the order they'll run. Otherwise in queue order. */
export function displayOrder<T extends { status: Status }>(items: T[]): T[] {
  return [
    ...items.filter((i) => FINISHED.includes(i.status)),
    ...items.filter((i) => i.status === "compressing"),
    ...items.filter((i) => i.status === "waiting"),
  ];
}

/** Footer status: total saved, only when there's a saving. */
/** Whether Clean up has anything to clear: done, skipped, failed or
 * cancelled videos. */
export function canCleanUp(items: Item[]): boolean {
  return items.some((i) =>
    ["done", "skipped", "failed", "cancelled"].includes(i.status),
  );
}

export function footerStatus(snapshot: Snapshot): string {
  if (snapshot.toolsError) return "Can’t compress in this build";
  if (snapshot.scanning) return "Scanning…";
  const total = snapshot.items.reduce((sum, item) => sum + saved(item), 0);
  return total > 0 ? `${formatBytes(total)} saved` : "";
}

export type MainAction = "start" | "pause" | "resume" | null;

export function mainAction(snapshot: Snapshot): {
  label: string;
  action: MainAction;
  primary: boolean;
} {
  // Only when there's something to start or pause: cancelled, done,
  // skipped and failed videos don't count.
  const active = snapshot.items.some(
    (i) => i.status === "waiting" || i.status === "compressing",
  );
  if (snapshot.running && !snapshot.paused) {
    return { label: "Pause", action: active ? "pause" : null, primary: false };
  }
  if (snapshot.running && snapshot.paused) {
    return { label: "Start", action: active ? "resume" : null, primary: true };
  }
  // With "Start automatically" on, videos start as they're added, so there's no Start button.
  const waiting = snapshot.items.some((i) => i.status === "waiting");
  const startable =
    waiting && !snapshot.toolsError && !snapshot.settings.startAutomatically;
  return {
    label: "Start",
    action: startable ? "start" : null,
    primary: true,
  };
}
