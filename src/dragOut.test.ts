import { beforeEach, describe, expect, it, vi } from "vitest";

const startDrag = vi.fn(() => Promise.resolve());
vi.mock("@crabnebula/tauri-plugin-drag", () => ({ startDrag }));

const { shownFiles, dragOut } = await import("./dragOut");
const { done, item } = await import("./test/fixtures");

beforeEach(() => startDrag.mockClear());

describe("dragging videos out", () => {
  it("takes the new file for done videos and the original otherwise", () => {
    expect(
      shownFiles([done(1, 1), item(2), item(3, { status: "failed" })]),
    ).toEqual([
      "/Videos/clip1.tamp.mov",
      "/Videos/clip2.mov",
      "/Videos/clip3.mov",
    ]);
  });

  it("drags the files with the row's thumbnail", () => {
    const first = { ...done(1, 1), thumbnail: "/cache/1.jpg" };
    dragOut([first, done(2, 1)], first);
    expect(startDrag).toHaveBeenCalledWith({
      item: ["/Videos/clip1.tamp.mov", "/Videos/clip2.tamp.mov"],
      icon: "/cache/1.jpg",
    });
  });

  it("does nothing with no videos", () => {
    dragOut([], item(1));
    expect(startDrag).not.toHaveBeenCalled();
  });
});
