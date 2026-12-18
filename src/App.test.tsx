import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { showListMenu, showRowMenu } from "./rowMenu";
import { useStore } from "./store";
import { done, item, snapshot } from "./test/fixtures";
import type { Snapshot } from "./types";

vi.mock("./rowMenu", async (original) => ({
  ...(await original<typeof import("./rowMenu")>()),
  showRowMenu: vi.fn(),
  showListMenu: vi.fn(),
}));

let state: Snapshot;
/** What remove_items answers: false when the person chose not to stop a
 * compressing video. */
let removeAnswer = true;
const calls: { cmd: string; args: unknown }[] = [];
const called = (cmd: string) => calls.filter((c) => c.cmd === cmd);

beforeEach(() => {
  calls.length = 0;
  removeAnswer = true;
  mockWindows("main");
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      if (cmd === "get_state") return state;
      if (cmd === "remove_items") return removeAnswer;
      return null;
    },
    { shouldMockEvents: true },
  );
  useStore.setState({
    snapshot: null,
    selected: [],
    anchor: null,
    cursor: null,
  });
  window.history.replaceState({}, "", "/");
});

afterEach(() => {
  cleanup();
  clearMocks();
});

async function renderApp(s: Snapshot) {
  state = s;
  render(<App />);
  await act(async () => {});
}

describe("empty window", () => {
  it("shows the drop zone and no Compress button", async () => {
    await renderApp(snapshot());
    expect(
      screen.getByRole("button", { name: "Add videos or folders" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Start" })).toBeNull();
    expect(screen.getByText("Tamp")).toBeInTheDocument();
  });

  it("adds videos from the drop zone and the + button", async () => {
    await renderApp(snapshot());
    fireEvent.click(
      screen.getByRole("button", { name: "Add videos or folders" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Add videos…" }));
    expect(called("choose_files")).toHaveLength(2);
  });
});

describe("queue", () => {
  const items = [
    done(1, 1_120_000_000),
    item(2, { status: "compressing", stage: "encoding", progress: 0.5 }),
    item(3),
    item(4),
  ];

  it("shows each row's title and status line", async () => {
    await renderApp(snapshot({ items }));
    expect(screen.getByText("clip1.mov")).toBeInTheDocument();
    expect(
      screen.getByText("1.18 GB saved", { selector: ".meta" }),
    ).toBeInTheDocument();
    expect(screen.getAllByText("Waiting")).toHaveLength(2);
    expect(
      screen.getAllByRole("img", { name: "Waiting" })[0],
    ).toBeInTheDocument();
    expect(
      screen.getByText("1.18 GB saved", { selector: ".status" }),
    ).toBeInTheDocument();
  });

  it("shows the Clean up button only when there's something to clear", async () => {
    await renderApp(snapshot({ items: [item(1)] }));
    expect(screen.queryByRole("button", { name: "Clean up" })).toBeNull();
    cleanup();
    await renderApp(snapshot({ items: [done(1, 1), item(2)] }));
    fireEvent.click(screen.getByRole("button", { name: "Clean up" }));
    expect(called("clean_up")).toHaveLength(1);
  });

  it("hides Start once nothing is waiting", async () => {
    await renderApp(snapshot({ items: [done(1, 1_120_000_000)] }));
    expect(screen.queryByRole("button", { name: "Start" })).toBeNull();
  });

  it("starts compressing", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    expect(called("start_queue")).toHaveLength(1);
  });

  it("shows Pause while running", async () => {
    await renderApp(snapshot({ items, running: true }));
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(called("pause_queue")).toHaveLength(1);
  });

  it("selects with the arrow keys and opens on double-click", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(useStore.getState().selected).toEqual([1]);
    fireEvent.keyDown(window, { key: "ArrowDown" });
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(useStore.getState().selected).toEqual([3]);
    fireEvent.keyDown(window, { key: "ArrowUp" });
    expect(useStore.getState().selected).toEqual([2]);
    fireEvent.doubleClick(screen.getByText("clip4.mov"));
    expect(called("open_item")[0].args).toMatchObject({ id: 4 });
  });

  it("selects a row on click and removes it with Delete", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.pointerDown(screen.getByText("clip3.mov"));
    expect(useStore.getState().selected).toEqual([3]);
    await act(async () => {
      fireEvent.keyDown(window, { key: "Backspace" });
    });
    expect(called("remove_items")[0].args).toMatchObject({ ids: [3] });
    expect(useStore.getState().selected).toEqual([4]);
    // ⌘⌫ does nothing here, and ⌘⇧⌫ is Clean up, from the menu.
    fireEvent.keyDown(window, { key: "Backspace", metaKey: true });
    fireEvent.keyDown(window, {
      key: "Backspace",
      metaKey: true,
      shiftKey: true,
    });
    expect(called("remove_items")).toHaveLength(1);
  });

  it("extends the selection with Shift and ⌘, as in Finder", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.pointerDown(screen.getByText("clip2.mov"));
    fireEvent.pointerDown(screen.getByText("clip4.mov"), { shiftKey: true });
    expect(useStore.getState().selected).toEqual([2, 3, 4]);
    fireEvent.pointerDown(screen.getByText("clip3.mov"), { metaKey: true });
    expect(useStore.getState().selected).toEqual([2, 4]);
    fireEvent.pointerDown(screen.getByText("clip1.mov"), { metaKey: true });
    expect(useStore.getState().selected).toEqual([1, 2, 4]);
    // A plain click selects only that row.
    fireEvent.pointerDown(screen.getByText("clip3.mov"));
    expect(useStore.getState().selected).toEqual([3]);
    fireEvent.keyDown(window, { key: "ArrowUp", shiftKey: true });
    fireEvent.keyDown(window, { key: "ArrowUp", shiftKey: true });
    expect(useStore.getState().selected).toEqual([1, 2, 3]);
    fireEvent.keyDown(window, { key: "ArrowDown", shiftKey: true });
    expect(useStore.getState().selected).toEqual([2, 3]);
  });

  it("drags finished videos out as their compressed files", async () => {
    await renderApp(snapshot({ items: [done(1, 1), done(2, 1), item(3)] }));
    fireEvent.pointerDown(screen.getByText("clip1.mov"));
    fireEvent.pointerDown(screen.getByText("clip2.mov"), { shiftKey: true });
    // Pressing a selected row keeps the selection, so both are dragged.
    fireEvent.pointerDown(screen.getByText("clip1.mov"), {
      clientX: 10,
      clientY: 10,
    });
    expect(useStore.getState().selected).toEqual([1, 2]);
    fireEvent.pointerMove(window, { clientX: 30, clientY: 10 });
    await act(async () => {});
    expect(called("plugin:drag|start_drag")[0]?.args).toMatchObject({
      item: ["/Videos/clip1.tamp.mov", "/Videos/clip2.tamp.mov"],
    });
    // A click without a drag selects just that row.
    fireEvent.pointerDown(screen.getByText("clip2.mov"));
    fireEvent.pointerUp(window);
    expect(useStore.getState().selected).toEqual([2]);
  });

  it("doesn't drag out videos that aren't finished", async () => {
    await renderApp(snapshot({ items: [item(1, { status: "failed" })] }));
    fireEvent.pointerDown(screen.getByText("clip1.mov"), {
      clientX: 10,
      clientY: 10,
    });
    fireEvent.pointerMove(window, { clientX: 40, clientY: 10 });
    fireEvent.pointerUp(window);
    await act(async () => {});
    expect(called("plugin:drag|start_drag")).toHaveLength(0);
  });

  it("opens and removes every selected video", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.pointerDown(screen.getByText("clip2.mov"));
    fireEvent.pointerDown(screen.getByText("clip3.mov"), { shiftKey: true });
    fireEvent.keyDown(window, { key: "Enter" });
    expect(called("open_item").map((c) => c.args)).toEqual([
      { id: 2 },
      { id: 3 },
    ]);
    // Video 2 is compressing: Tamp asks first, and here the answer is no.
    removeAnswer = false;
    await act(async () => {
      fireEvent.keyDown(window, { key: "Delete" });
    });
    expect(called("remove_items")[0].args).toEqual({ ids: [2, 3] });
    expect(useStore.getState().selected).toEqual([2, 3]);
    removeAnswer = true;
    await act(async () => {
      fireEvent.keyDown(window, { key: "Delete" });
    });
    expect(useStore.getState().selected).toEqual([4]);
  });

  it("selects every video from Edit > Select All", async () => {
    await renderApp(snapshot({ items }));
    await act(() => emit("select-all"));
    expect(useStore.getState().selected).toEqual([1, 2, 3, 4]);
  });

  it("right-clicking a selected row shows the menu for the selection", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.pointerDown(screen.getByText("clip2.mov"));
    fireEvent.pointerDown(screen.getByText("clip3.mov"), { shiftKey: true });
    fireEvent.contextMenu(screen.getByText("clip3.mov"));
    expect(showRowMenu).toHaveBeenLastCalledWith([
      expect.objectContaining({ id: 2 }),
      expect.objectContaining({ id: 3 }),
    ]);
    // Any other row is selected on its own.
    fireEvent.contextMenu(screen.getByText("clip1.mov"));
    expect(useStore.getState().selected).toEqual([1]);
  });

  it("shows the Remove menu on right-click", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.contextMenu(screen.getByText("clip3.mov"));
    expect(useStore.getState().selected).toEqual([3]);
    expect(showRowMenu).toHaveBeenCalledWith([
      expect.objectContaining({ id: 3 }),
    ]);
  });

  it("shows a row's details after hovering it briefly", async () => {
    vi.useFakeTimers();
    try {
      await renderApp(snapshot({ items: [item(1), item(2)] }));
      fireEvent.mouseEnter(
        screen.getByText("clip2.mov").closest(".row") as Element,
      );
      expect(screen.queryByRole("tooltip")).toBeNull();
      act(() => {
        vi.advanceTimersByTime(500);
      });
      expect(screen.getByRole("tooltip")).toHaveTextContent("Waiting");
      fireEvent.mouseLeave(
        screen.getByText("clip2.mov").closest(".row") as Element,
      );
      act(() => {
        vi.advanceTimersByTime(200);
      });
      expect(screen.queryByRole("tooltip")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows the list menu on right-click of the empty area", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.contextMenu(screen.getByRole("listbox", { name: "Videos" }));
    expect(showListMenu).toHaveBeenCalled();
  });

  it("retries a failed video from its icon", async () => {
    await renderApp(
      snapshot({ items: [item(1, { status: "failed", error: "Oops." })] }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "Couldn’t compress. Try again" }),
    );
    expect(called("retry_item")[0].args).toMatchObject({ id: 1 });
  });
});

describe("settings", () => {
  async function renderSettings(s: Snapshot) {
    window.history.replaceState({}, "", "/?window=settings");
    await renderApp(s);
  }

  it("opens the Settings window from the gear", async () => {
    await renderApp(snapshot());
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(called("open_settings")).toHaveLength(1);
  });

  it("shows the app-wide settings in their own window", async () => {
    await renderSettings(snapshot());
    expect(screen.getByText("Tamp Settings")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Quality" })).toBeInTheDocument();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("warns while videos are compressing", async () => {
    await renderSettings(
      snapshot({
        running: true,
        items: [item(1, { status: "compressing", stage: "encoding" })],
      }),
    );
    expect(screen.getByRole("status")).toHaveTextContent(
      "Videos are compressing",
    );
    expect(screen.getByRole("status")).toHaveTextContent(
      "Changes apply to videos still waiting, not to ones being compressed or already done.",
    );
  });

  it("points to System Settings when notifications are blocked", async () => {
    await renderSettings(snapshot({ notifications: "denied" }));
    expect(
      screen.getByText(/Notifications for Tamp are turned off/),
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("link", { name: "Turn on" }));
    expect(called("open_notification_settings")).toHaveLength(1);
  });

  it("changes quality from the dropdown", async () => {
    await renderSettings(snapshot());
    fireEvent.click(screen.getByRole("button", { name: "Quality" }));
    expect(screen.getByRole("option", { name: /Balanced/ })).toHaveTextContent(
      "Fine on a TV (VMAF 91).",
    );
    expect(
      screen.getByRole("option", { name: /Visually lossless/ }),
    ).toHaveTextContent("Recommended (VMAF 95; default).");
    fireEvent.click(screen.getByRole("option", { name: /Archival/ }));
    expect(called("set_settings")[0].args).toMatchObject({
      settings: { quality: "archival" },
    });
  });

  it("shows Target VMAF only for Custom, and snaps it to 70–99", async () => {
    await renderSettings(snapshot());
    expect(screen.queryByLabelText("Target VMAF")).toBeNull();
    cleanup();
    await renderSettings(
      snapshot({
        settings: { ...snapshot().settings, quality: "custom", customVmaf: 99 },
      }),
    );
    const input = screen.getByLabelText("Target VMAF");
    expect(screen.getByRole("button", { name: "Increase" })).toBeDisabled();
    fireEvent.change(input, { target: { value: "150" } });
    fireEvent.blur(input);
    expect(called("set_settings")).toHaveLength(0);
    fireEvent.change(input, { target: { value: "12" } });
    fireEvent.blur(input);
    expect(called("set_settings")[0].args).toMatchObject({
      settings: { customVmaf: 70 },
    });
  });

  it("resets to the defaults", async () => {
    await renderSettings(snapshot());
    fireEvent.click(screen.getByRole("button", { name: "Reset to Defaults" }));
    expect(called("reset_settings")).toHaveLength(1);
  });
});

describe("Include subfolders?", () => {
  it("ignores the window while macOS asks", async () => {
    await renderApp(
      snapshot({
        items: [item(1)],
        prompt: { folder: "Holidays", remaining: 1 },
      }),
    );
    expect(document.querySelector("main")).toHaveAttribute("inert");
  });
});
