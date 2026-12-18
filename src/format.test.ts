import { describe, expect, it } from "vitest";
import {
  displayOrder,
  fitStatus,
  footerStatus,
  formatBytes,
  formatDuration,
  mainAction,
  middleEllipsis,
  shownName,
  statusText,
} from "./format";
import { done, item, snapshot } from "./test/fixtures";
import type { SkipReason } from "./types";

describe("formatting", () => {
  it("formats sizes", () => {
    expect(formatBytes(1_180_000_000)).toBe("1.18 GB");
    expect(formatBytes(396_000_000)).toBe("396 MB");
    expect(formatBytes(1_200)).toBe("1 KB");
  });

  it("formats durations", () => {
    expect(formatDuration(20)).toBe("less than a minute");
    expect(formatDuration(60)).toBe("1 minute");
    expect(formatDuration(9 * 60)).toBe("9 minutes");
    expect(formatDuration(80 * 60)).toBe("1 hour 20 minutes");
    expect(formatDuration(120 * 60)).toBe("2 hours");
  });
});

describe("row status text", () => {
  const skipped = (reason: SkipReason) =>
    item(1, { status: "skipped", outcome: { kind: "skipped", reason } });

  it("gives short and long text for each state", () => {
    expect(statusText(item(1))).toEqual({ short: "Waiting", long: "Waiting" });
    expect(
      statusText(
        item(1, {
          status: "compressing",
          stage: "encoding",
          progress: 0.62,
          etaSeconds: 540,
        }),
      ),
    ).toEqual({ short: "9 min left", long: "62% · 9 min left" });
    expect(
      statusText(
        item(1, {
          status: "compressing",
          stage: "searchingQuality",
          attempt: [2, 6],
        }),
      ),
    ).toEqual({ short: "Checking", long: "Checking quality · test 2 of 6" });
    expect(statusText(done(1, 1_120_000_000))).toEqual({
      short: "1.18 GB saved",
      long: "1.18 GB saved (51%)",
    });
    expect(statusText(item(1, { status: "cancelled" }))).toEqual({
      short: "Cancelled",
      long: "Cancelled",
    });
  });

  it("says why a video was skipped", () => {
    expect(
      statusText(
        skipped({
          kind: "tooSmall",
          savingPercent: 6.2,
          saved: 6_200_000,
          minSaving: { percent: 10, bytes: 0 },
        }),
      ),
    ).toEqual({ short: "Skipped", long: "Skipped (would only save 6%)" });
    expect(
      statusText(
        skipped({
          kind: "tooSmall",
          savingPercent: 40,
          saved: 4_000_000,
          minSaving: { percent: 10, bytes: 20_000_000 },
        }),
      ).long,
    ).toBe("Skipped (would only save 4 MB)");
    expect(
      statusText(
        skipped({
          kind: "tooSmall",
          savingPercent: 0.3,
          saved: 300_000,
          minSaving: { percent: 10, bytes: 0 },
        }),
      ).long,
    ).toBe("Skipped (no smaller)");
    expect(
      statusText(
        skipped({ kind: "noSaving", size: 396_000_000, original: 402_000_000 }),
      ).long,
    ).toBe("Skipped (no smaller)");
    expect(
      statusText(
        skipped({ kind: "outputExists", path: "/Videos/clip1.tamp.mov" }),
      ).long,
    ).toBe("Skipped (already compressed)");
  });

  it("says briefly why a video failed", () => {
    const failed = (error: string | null) =>
      statusText(item(1, { status: "failed", error }));
    expect(
      failed(
        "This file isn't a complete video. It may still be copying, or it may be damaged.",
      ),
    ).toEqual({ short: "Failed", long: "Failed (incomplete or damaged)" });
    expect(failed("There isn't enough space on the disk.").long).toBe(
      "Failed (disk full)",
    );
    expect(
      failed("Something went wrong while compressing this video.").long,
    ).toBe("Failed (couldn’t compress)");
  });

  it("words a tiny saving plainly", () => {
    const tiny = done(1, 1);
    if (tiny.outcome?.kind === "done") tiny.outcome.savingPercent = 0.4;
    expect(statusText(tiny).long).toMatch(/\(less than 1%\)$/);
  });
});

describe("the list's order", () => {
  it("shows finished videos, then the one compressing, then the queue", () => {
    const list = [
      item(1),
      item(2, { status: "compressing" }),
      done(3, 1),
      item(4, { status: "failed" }),
      item(5),
    ];
    expect(displayOrder(list).map((i) => i.id)).toEqual([3, 4, 2, 1, 5]);
  });

  it("shows the new file's name once a video is done", () => {
    expect(shownName(done(1, 1))).toBe("clip1.tamp.mov");
    expect(shownName(item(1))).toBe("clip1.mov");
  });
});

describe("footer", () => {
  it("shows only the total saved, and only when there is one", () => {
    expect(footerStatus(snapshot({ items: [item(1)] }))).toBe("");
    expect(
      footerStatus(snapshot({ items: [done(1, 1_120_000_000), item(2)] })),
    ).toBe("1.18 GB saved");
  });

  it("hides Start when nothing is waiting", () => {
    expect(mainAction(snapshot())).toEqual({
      label: "Start",
      action: null,
      primary: true,
    });
    expect(mainAction(snapshot({ items: [done(1, 1)] })).action).toBe(null);
    expect(mainAction(snapshot({ items: [item(1)] })).action).toBe("start");
  });

  it("hides Start when only cancelled or finished videos are left", () => {
    const cancelled = item(1, { status: "cancelled" });
    expect(
      mainAction(snapshot({ items: [cancelled, done(2, 1)] })).action,
    ).toBe(null);
    expect(
      mainAction(snapshot({ items: [cancelled], running: true, paused: true }))
        .action,
    ).toBe(null);
  });

  it("hides Start when videos start automatically", () => {
    const auto = snapshot({
      items: [item(1)],
      settings: { ...snapshot().settings, startAutomatically: true },
    });
    expect(mainAction(auto).action).toBe(null);
    expect(mainAction({ ...auto, running: true }).label).toBe("Pause");
  });

  it("becomes Pause while running", () => {
    const running = snapshot({ items: [item(1)], running: true });
    expect(mainAction(running)).toEqual({
      label: "Pause",
      action: "pause",
      primary: false,
    });
    expect(mainAction({ ...running, paused: true }).action).toBe("resume");
  });
});

describe("fitStatus", () => {
  it("shows the most status text that fits", () => {
    expect(fitStatus(200, 150, 60)).toBe("long");
    expect(fitStatus(150, 150, 60)).toBe("long");
    expect(fitStatus(100, 150, 60)).toBe("short");
    expect(fitStatus(40, 150, 60)).toBe("none");
    expect(fitStatus(-20, 150, 60)).toBe("none");
  });
});

describe("middleEllipsis", () => {
  const chars = (t: string) => Array.from(t).length;
  it("keeps a name that fits", () => {
    expect(middleEllipsis("clip.mov", 8, chars)).toBe("clip.mov");
  });
  it("cuts the middle, keeping the start and the extension", () => {
    expect(middleEllipsis("holiday-in-cornwall-2026.mov", 15, chars)).toBe(
      "holiday…026.mov",
    );
    expect(middleEllipsis("abcdef", 1, chars)).toBe("…");
  });
});
