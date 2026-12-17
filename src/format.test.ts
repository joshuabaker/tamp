import { describe, expect, it } from "vitest";
import {
  footerStatus,
  formatBytes,
  formatDuration,
  mainAction,
  rowLine,
  statusTip,
} from "./format";
import { done, item, snapshot } from "./test/fixtures";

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

describe("row text", () => {
  it("shows the line under each title", () => {
    expect(rowLine(item(1))).toBe("Waiting");
    expect(
      rowLine(
        item(1, { status: "compressing", stage: "encoding", etaSeconds: 540 }),
      ),
    ).toBe("9 minutes left");
    expect(
      rowLine(item(1, { status: "compressing", stage: "searchingQuality" })),
    ).toBe("Checking quality");
    expect(rowLine(done(1, 1_120_000_000))).toBe("1.18 GB saved");
    expect(rowLine(item(1, { status: "skipped" }))).toBe("Skipped");
    expect(rowLine(item(1, { status: "failed" }))).toBe("Failed");
  });

  it("builds the status tooltips", () => {
    expect(statusTip(item(1, { etaSeconds: 48 * 60 }))).toEqual({
      title: "Waiting",
      body: "Should take about 48 minutes",
    });
    expect(
      statusTip(
        item(1, {
          status: "compressing",
          stage: "searchingQuality",
          attempt: [2, 6],
        }),
      ).title,
    ).toBe("Checking quality · test 2 of 6");
    expect(
      statusTip(
        item(1, {
          status: "compressing",
          stage: "encoding",
          progress: 0.62,
          etaSeconds: 540,
        }),
      ),
    ).toEqual({ title: "Encoding 62%", body: "About 9 minutes left" });
    expect(statusTip(done(1, 1_120_000_000))).toEqual({
      title: "Done · 51% smaller",
      table: [
        ["Original", "2.30 GB"],
        ["New", "1.12 GB"],
        ["Saved", "1.18 GB"],
      ],
    });
  });

  it("explains both kinds of Skipped", () => {
    const tooSmall = item(1, {
      status: "skipped",
      outcome: {
        kind: "skipped",
        reason: { kind: "tooSmall", savingPercent: 6.2, minSaving: 10 },
      },
    });
    expect(statusTip(tooSmall).body).toBe(
      "It would only save 6%, below your 10% minimum",
    );
    const noSaving = item(1, {
      status: "skipped",
      outcome: {
        kind: "skipped",
        reason: { kind: "noSaving", size: 396_000_000, original: 402_000_000 },
      },
    });
    expect(statusTip(noSaving).body).toBe(
      "The new file came out at 396 MB, no smaller than the 402 MB original, so the original was kept",
    );
  });

  it("explains a skip because the output is already there", () => {
    const exists = item(1, {
      status: "skipped",
      outcome: {
        kind: "skipped",
        reason: { kind: "outputExists", path: "/Videos/clip1.tamp.mov" },
      },
    });
    expect(statusTip(exists).body).toBe(
      "“clip1.tamp.mov” is already next to it, so this video was left alone",
    );
  });

  it("words a zero saving plainly", () => {
    const none = item(1, {
      status: "skipped",
      outcome: {
        kind: "skipped",
        reason: { kind: "tooSmall", savingPercent: 0.3, minSaving: 10 },
      },
    });
    expect(statusTip(none).body).toBe(
      "It wouldn’t save any space, so it was left alone",
    );
    const tiny = done(1, 1);
    if (tiny.outcome?.kind === "done") tiny.outcome.savingPercent = 0.4;
    expect(statusTip(tiny).title).toBe("Done · less than 1% smaller");
  });

  it("explains cancelled videos", () => {
    const cancelled = item(1, { status: "cancelled" });
    expect(rowLine(cancelled)).toBe("Cancelled");
    expect(statusTip(cancelled).title).toBe("Cancelled");
  });

  it("asks to retry failures", () => {
    const failed = item(1, {
      status: "failed",
      error: "The video stream couldn’t be read.",
    });
    expect(statusTip(failed)).toEqual({
      title: "Couldn’t compress",
      body: "The video stream couldn’t be read.",
    });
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
