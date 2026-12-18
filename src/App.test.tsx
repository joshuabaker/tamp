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
/** What choose_option answers: the chosen option's index, or null. */
let chooseAnswer: number | null = null;
const calls: { cmd: string; args: unknown }[] = [];
const called = (cmd: string) => calls.filter((c) => c.cmd === cmd);

beforeEach(() => {
  calls.length = 0;
  removeAnswer = true;
  chooseAnswer = null;
  mockWindows("main");
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      if (cmd === "get_state") return state;
      if (cmd === "remove_items") return removeAnswer;
      if (cmd === "choose_option") return chooseAnswer;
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

  it("shows one row per video, with status text and an actions button", async () => {
    await renderApp(snapshot({ items }));
    // A done video shows its new file.
    expect(screen.getByText("clip1.tamp.mov")).toBeInTheDocument();
    expect(screen.queryByText("clip1.mov")).toBeNull();
    expect(
      screen.getByText("1.18 GB saved (51%)", { selector: ".c-txt" }),
    ).toBeInTheDocument();
    // The long text is the row's tooltip.
    expect(screen.getByText("clip1.tamp.mov").closest(".row")).toHaveAttribute(
      "title",
      "1.18 GB saved (51%)",
    );
    expect(screen.getAllByRole("img", { name: "Waiting" })).toHaveLength(2);
    expect(
      screen.getAllByRole("button", { name: /^Actions for / }),
    ).toHaveLength(4);
    expect(
      screen.getByText("1.18 GB saved", { selector: ".status" }),
    ).toBeInTheDocument();
  });

  it("groups finished and compressing videos above the queued ones", async () => {
    await renderApp(
      snapshot({
        items: [item(1), item(2, { status: "compressing" }), done(3, 1)],
      }),
    );
    const order = Array.from(document.querySelectorAll(".row, .queued")).map(
      (el) => (el.classList.contains("queued") ? "Queued" : el.textContent),
    );
    expect(order[0]).toContain("clip3.tamp.mov");
    expect(order[1]).toContain("clip2.mov");
    expect(order[2]).toBe("Queued");
    expect(order[3]).toContain("clip1.mov");
  });

  it("shows no Queued divider when nothing has started", async () => {
    await renderApp(snapshot({ items: [item(1), item(2)] }));
    expect(document.querySelector(".queued")).toBeNull();
  });

  it("shows the new file's name when a video finishes", async () => {
    await renderApp(snapshot({ items: [item(1, { status: "compressing" })] }));
    await act(async () => {
      useStore
        .getState()
        .setSnapshot(snapshot({ seq: 99, items: [done(1, 1)] }));
    });
    expect(document.querySelector(".name")).toHaveTextContent("clip1.tamp.mov");
  });

  it("opens the row menu from the actions button", async () => {
    await renderApp(snapshot({ items }));
    fireEvent.click(
      screen.getByRole("button", { name: "Actions for clip3.mov" }),
    );
    expect(useStore.getState().selected).toEqual([3]);
    expect(showRowMenu).toHaveBeenLastCalledWith(
      [expect.objectContaining({ id: 3 })],
      expect.objectContaining({ x: expect.any(Number) }),
    );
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
    fireEvent.pointerDown(screen.getByText("clip1.tamp.mov"), {
      metaKey: true,
    });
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

  it("drags files out from the thumbnail", async () => {
    await renderApp(snapshot({ items: [done(1, 1), done(2, 1), item(3)] }));
    const thumb = (name: string) => screen.getByRole("img", { name });
    fireEvent.pointerDown(screen.getByText("clip1.tamp.mov"));
    fireEvent.pointerDown(screen.getByText("clip2.tamp.mov"), {
      shiftKey: true,
    });
    // Pressing a selected row's thumbnail keeps the selection.
    fireEvent.pointerDown(thumb("clip1.tamp.mov"), {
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
    fireEvent.pointerDown(thumb("clip2.tamp.mov"));
    fireEvent.pointerUp(window);
    expect(useStore.getState().selected).toEqual([2]);
    // A video that isn't done drags its original.
    fireEvent.pointerDown(thumb("clip3.mov"), { clientX: 10, clientY: 10 });
    fireEvent.pointerMove(window, { clientX: 40, clientY: 10 });
    await act(async () => {});
    expect(called("plugin:drag|start_drag")[1]?.args).toMatchObject({
      item: ["/Videos/clip3.mov"],
    });
  });

  it("only drags files out from the thumbnail", async () => {
    await renderApp(snapshot({ items: [done(1, 1)] }));
    fireEvent.pointerDown(screen.getByText("clip1.tamp.mov"), {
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
    fireEvent.contextMenu(screen.getByText("clip1.tamp.mov"));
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
      screen.getByRole("button", {
        name: "Failed (couldn’t compress). Try again",
      }),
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

  it("changes quality from the native dropdown menu", async () => {
    await renderSettings(snapshot());
    fireEvent.click(screen.getByRole("button", { name: "Quality" }));
    await act(async () => {});
    const menu = called("choose_option")[0].args as {
      options: { title: string; subtitle: string | null }[];
      selected: number;
    };
    // Each option's description is the menu item's muted help text.
    expect(menu.options).toContainEqual({
      title: "Balanced",
      subtitle: "Small differences only if compared side by side (VMAF 91).",
    });
    expect(menu.options[menu.selected].title).toBe("Balanced");
    expect(called("set_settings")).toHaveLength(0);
  });

  it("saves the option chosen from the native menu", async () => {
    chooseAnswer = 3;
    await renderSettings(snapshot());
    fireEvent.click(screen.getByRole("button", { name: "Quality" }));
    await act(async () => {});
    expect(called("set_settings")[0].args).toMatchObject({
      settings: { quality: "archival" },
    });
  });

  it("offers every encoder speed in title case, Fast selected", async () => {
    await renderSettings(snapshot());
    fireEvent.click(screen.getByRole("button", { name: "Encoder speed" }));
    await act(async () => {});
    const menu = called("choose_option")[0].args as {
      options: { title: string }[];
      selected: number;
    };
    expect(menu.options.map((o) => o.title)).toEqual([
      "Ultrafast",
      "Superfast",
      "Very Fast",
      "Faster",
      "Fast",
      "Medium",
      "Slow",
      "Slower",
      "Very Slow",
      "Placebo",
    ]);
    expect(menu.options[menu.selected].title).toBe("Fast");
  });

  it("starts Custom skipping from the percentage chosen before", async () => {
    chooseAnswer = 4;
    await renderSettings(
      snapshot({ settings: { ...snapshot().settings, skipBelow: 20 } }),
    );
    expect(screen.queryByLabelText("Percentage")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Skip small savings" }));
    await act(async () => {});
    expect(called("set_settings")[0].args).toMatchObject({
      settings: { skipCustom: true, customSkipPercent: 20 },
    });
  });

  it("takes fractions in the custom skip thresholds", async () => {
    await renderSettings(
      snapshot({
        settings: { ...snapshot().settings, skipCustom: true },
      }),
    );
    const size = screen.getByLabelText("Size in MB");
    fireEvent.change(size, { target: { value: "0.01" } });
    expect(called("set_settings").slice(-1)[0]?.args).toMatchObject({
      settings: { customSkipMb: 0.01 },
    });
    const percent = screen.getByLabelText("Percentage");
    fireEvent.change(percent, { target: { value: "150" } });
    fireEvent.blur(percent);
    expect(called("set_settings").slice(-1)[0]?.args).toMatchObject({
      settings: { customSkipPercent: 100 },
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
