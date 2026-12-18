import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MORPH_MS, TextMorph } from "./TextMorph";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const chars = (root: HTMLElement, sel = ".morph-ch:not(.morph-exit)") =>
  Array.from(root.querySelectorAll<HTMLElement>(sel));

describe("text morph", () => {
  it("keeps the characters that stay and fades out the rest", () => {
    vi.useFakeTimers();
    const { container, rerender } = render(<TextMorph text="9 min left" />);
    const kept = chars(container).slice(1);
    rerender(<TextMorph text="8 min left" />);
    expect(
      chars(container)
        .map((el) => el.textContent)
        .join(""),
    ).toBe("8 min left");
    // " min left" is the same nine elements, moved rather than redrawn.
    expect(chars(container).slice(1)).toEqual(kept);
    expect(chars(container, ".morph-exit").map((el) => el.textContent)).toEqual(
      ["9"],
    );
    act(() => {
      vi.advanceTimersByTime(MORPH_MS);
    });
    expect(chars(container, ".morph-exit")).toHaveLength(0);
    expect(container.querySelector(".morph-sr")).toHaveTextContent(
      "8 min left",
    );
  });

  it("handles inserted text and repeated changes", () => {
    const { container, rerender } = render(<TextMorph text="clip1.mov" />);
    rerender(<TextMorph text="clip1.tamp.mov" />);
    rerender(<TextMorph text="1.18 GB saved" />);
    expect(
      chars(container)
        .map((el) => el.textContent)
        .join(""),
    ).toBe("1.18 GB saved");
  });
});
