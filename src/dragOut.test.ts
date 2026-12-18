import { beforeEach, describe, expect, it, vi } from "vitest";

const startDrag = vi.fn(() => Promise.resolve());
vi.mock("@crabnebula/tauri-plugin-drag", () => ({ startDrag }));

const { compressedFiles, dragOut } = await import("./dragOut");
const { done, item } = await import("./test/fixtures");

beforeEach(() => startDrag.mockClear());

describe("dragging videos out", () => {
  it("takes only the compressed files of finished videos", () => {
    expect(
      compressedFiles([done(1, 1), item(2), item(3, { status: "failed" })]),
    ).toEqual(["/Videos/clip1.tamp.mov"]);
  });

  it("drags the files with the row's thumbnail", () => {
    const first = { ...done(1, 1), thumbnail: "/cache/1.jpg" };
    dragOut([first, done(2, 1)], first);
    expect(startDrag).toHaveBeenCalledWith({
      item: ["/Videos/clip1.tamp.mov", "/Videos/clip2.tamp.mov"],
      icon: "/cache/1.jpg",
    });
  });

  it("does nothing when none of them are finished", () => {
    dragOut([item(1)], item(1));
    expect(startDrag).not.toHaveBeenCalled();
  });
});
