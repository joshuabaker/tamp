import { beforeEach, describe, expect, it } from "vitest";
import { listMenuEntries, rowMenuEntries } from "./rowMenu";
import { useStore } from "./store";
import { done, item, snapshot } from "./test/fixtures";

const ids = (entries: ReturnType<typeof rowMenuEntries>) =>
  entries.map((e) => (e === "separator" ? "-" : e.id));

beforeEach(() => {
  useStore.setState({ snapshot: snapshot({ items: [item(1)] }) });
});

describe("row menu", () => {
  it("offers Open, Cancel and Remove for a waiting video", () => {
    expect(ids(rowMenuEntries([item(1)]))).toEqual([
      "open",
      "show-original",
      "cancel",
      "-",
      "remove",
    ]);
  });

  it("offers Add to queue for a cancelled video", () => {
    expect(ids(rowMenuEntries([item(1, { status: "cancelled" })]))).toEqual([
      "open",
      "show-original",
      "requeue",
      "-",
      "remove",
    ]);
  });

  it("offers Redo only when the settings have changed", () => {
    expect(ids(rowMenuEntries([done(1, 1)]))).not.toContain("redo");
    expect(ids(rowMenuEntries([{ ...done(1, 1), canRedo: true }]))).toContain(
      "redo",
    );
  });

  it("offers Try Again for a failed video", () => {
    expect(ids(rowMenuEntries([item(1, { status: "failed" })]))).toEqual([
      "open",
      "show-original",
      "retry",
      "-",
      "remove",
    ]);
  });

  it("offers each action that suits any of several selected videos", () => {
    const selection = [
      item(1, { status: "compressing" }),
      item(2, { status: "failed" }),
      item(3, { status: "cancelled" }),
    ];
    const entries = rowMenuEntries(selection);
    expect(ids(entries)).toEqual([
      "open",
      "show-original",
      "retry",
      "requeue",
      "cancel",
      "-",
      "remove",
    ]);
    const remove = entries.find((e) => e !== "separator" && e.id === "remove");
    expect(remove).toMatchObject({ text: "Remove 3 videos" });
    expect(remove).not.toMatchObject({ enabled: false });
  });

  it("groups the compressed file and the original, naming each", () => {
    const entries = rowMenuEntries([done(1, 1)]);
    expect(ids(entries).slice(0, 6)).toEqual([
      "open-compressed",
      "show-compressed",
      "-",
      "open-original",
      "show-original",
      "-",
    ]);
    const text = (i: number) => {
      const e = entries[i];
      return e === "separator" ? "-" : e.text;
    };
    expect([0, 1, 3, 4].map(text)).toEqual([
      "Open Compressed",
      "Show Compressed in Finder",
      "Open Original",
      "Show Original in Finder",
    ]);
  });

  it("offers one Open and Show in Finder once the original was replaced", () => {
    const replaced = done(1, 1);
    if (replaced.outcome?.kind === "done") {
      replaced.outcome.replacedOriginal = true;
    }
    const entries = rowMenuEntries([replaced]);
    expect(ids(entries)).not.toContain("show-original");
    expect(ids(entries)).not.toContain("open-original");
    expect(ids(entries)[0]).toBe("open");
    expect(
      entries.find((e) => e !== "separator" && e.id === "show-compressed"),
    ).toMatchObject({ text: "Show in Finder" });
  });

  it("can remove a video that's compressing, with Delete", () => {
    const entries = rowMenuEntries([item(1, { status: "compressing" })]);
    const remove = entries.find((e) => e !== "separator" && e.id === "remove");
    expect(remove).toMatchObject({ accelerator: "Backspace" });
    expect(remove).not.toMatchObject({ enabled: false });
  });

  it("offers Clean up once something is finished, failed or cancelled", () => {
    useStore.setState({
      snapshot: snapshot({ items: [item(1, { status: "failed" })] }),
    });
    expect(ids(listMenuEntries())).toEqual(["add", "clean-up"]);
    useStore.setState({ snapshot: snapshot({ items: [item(1)] }) });
    expect(ids(listMenuEntries())).toEqual(["add"]);
    useStore.setState({
      snapshot: snapshot({
        items: [done(1, 1), item(2, { status: "skipped" })],
      }),
    });
    expect(ids(rowMenuEntries([item(2)]))).toContain("clean-up");
    expect(ids(listMenuEntries())).toEqual(["add", "clean-up"]);
  });
});
