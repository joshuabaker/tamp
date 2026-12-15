import type { Item, OutputMode, Quality, Snapshot } from "./types";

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
    description:
      "Small differences if compared side by side. Fine on a TV (VMAF 91).",
  },
  {
    value: "visuallyLossless",
    name: "Visually lossless",
    description:
      "Looks the same as the original. Recommended (VMAF 95; default).",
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

export const skipOptions: Option<number>[] = [
  { value: 5, name: "Less than 5%" },
  { value: 10, name: "Less than 10%" },
  { value: 20, name: "Less than 20%" },
  { value: 30, name: "Less than 30%" },
  { value: 0, name: "Never skip" },
];

export const DEFAULT_PATTERN = "{path}/{filename}.hevc.{ext}";

export const saveOptions: Option<OutputMode>[] = [
  {
    value: "nextToOriginal",
    name: "Next to the original",
    description: "Saved in the same folder, as filename.hevc.ext.",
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

/** The line under a row's title. */
export function rowLine(item: Item): string {
  switch (item.status) {
    case "waiting":
      return "Waiting";
    case "compressing":
      if (item.etaSeconds !== null) {
        return `${capitalise(formatDuration(item.etaSeconds))} left`;
      }
      if (item.stage === "encoding") return "Encoding";
      if (item.stage === "verifying") return "Checking the new file";
      return "Checking quality";
    case "done":
      return `${formatBytes(saved(item))} saved`;
    case "skipped":
      return "Skipped";
    case "failed":
      return "Failed";
    case "cancelled":
      return "Cancelled";
  }
}

export interface Tip {
  title: string;
  body?: string;
  table?: [string, string][];
}

/** The status icon's tooltip. */
export function statusTip(item: Item): Tip {
  switch (item.status) {
    case "waiting":
      return {
        title: "Waiting",
        body:
          item.etaSeconds !== null
            ? `Should take about ${formatDuration(item.etaSeconds)}`
            : undefined,
      };
    case "compressing": {
      const left =
        item.etaSeconds !== null
          ? `About ${formatDuration(item.etaSeconds)} left`
          : undefined;
      if (item.stage === "encoding") {
        return {
          title: `Encoding ${formatPercent(item.progress * 100)}`,
          body: left,
        };
      }
      if (item.stage === "verifying") {
        return {
          title: `Checking the new file ${formatPercent(item.progress * 100)}`,
          body: left,
        };
      }
      const [step, of] = item.attempt ?? [1, 7];
      return {
        title: `Checking quality · test ${step} of ${of}`,
        body: "Finding the smallest size that still looks the same",
      };
    }
    case "done": {
      if (item.outcome?.kind !== "done") return { title: "Done" };
      const pct = item.outcome.savingPercent;
      return {
        title:
          pct < 1
            ? "Done · less than 1% smaller"
            : `Done · ${formatPercent(pct)} smaller`,
        table: [
          ["Original", formatBytes(item.size)],
          ["New", formatBytes(item.outcome.size)],
          ["Saved", formatBytes(saved(item))],
        ],
      };
    }
    case "skipped": {
      const reason =
        item.outcome?.kind === "skipped" ? item.outcome.reason : null;
      if (reason?.kind === "tooSmall") {
        // "It would only save 0%" reads badly, so no saving gets its own line.
        if (Math.round(reason.savingPercent) <= 0) {
          return {
            title: "Skipped",
            body: "It wouldn’t save any space, so it was left alone",
          };
        }
        return {
          title: "Skipped",
          body: `It would only save ${formatPercent(reason.savingPercent)}, below your ${reason.minSaving}% minimum`,
        };
      }
      if (reason?.kind === "outputExists") {
        const name = reason.path.split("/").pop() ?? reason.path;
        return {
          title: "Skipped",
          body: `“${name}” is already next to it, so this video was left alone`,
        };
      }
      if (reason?.kind === "noSaving") {
        return {
          title: "Skipped",
          body: `The new file came out at ${formatBytes(reason.size)}, no smaller than the ${formatBytes(reason.original)} original, so the original was kept`,
        };
      }
      return { title: "Skipped" };
    }
    case "failed":
      return {
        title: "Couldn’t compress",
        body:
          item.error ?? "Something went wrong while compressing this video.",
      };
    case "cancelled":
      return {
        title: "Cancelled",
        body: "Right-click and choose Add to queue to compress it.",
      };
  }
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
