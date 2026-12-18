import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect, useLayoutEffect, useState } from "react";
import { displayOrder } from "./format";
import "./styles/tokens.css";
import "./styles/app.css";
import { api } from "./api";
import { Footer, TitleBar } from "./components/Bars";
import { EmptyState } from "./components/EmptyState";
import { QueueList } from "./components/QueueList";
import { SettingsView } from "./components/SettingsView";
import { openVideos, removeVideos } from "./rowMenu";
import { connect, selectedItems, useStore } from "./store";

function useDarkMode(): boolean {
  const query = "(prefers-color-scheme: dark)";
  const [dark, setDark] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const media = window.matchMedia(query);
    const onChange = () => setDark(media.matches);
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, []);
  return dark;
}

function useFileDrop(): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const p = event.payload;
        // Nothing can be added while "Include subfolders?" is waiting.
        const asking = useStore.getState().snapshot?.prompt != null;
        if (p.type === "enter" || p.type === "over") setOver(!asking);
        else if (p.type === "leave") setOver(false);
        else if (p.type === "drop") {
          setOver(false);
          if (!asking && p.paths.length > 0) api.addPaths(p.paths);
        }
      })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
  return over;
}

/** ↑/↓ move the selection and Shift-↑/↓ extend it, as in Finder. Return
 * opens the selected videos and Delete removes them. ⌘A is Edit > Select
 * All, which the menu sends as an event. */
function useQueueKeys(active: boolean) {
  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target instanceof Element ? e.target : null;
      if (target?.closest("input, select, textarea, .qmenu")) return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const { snapshot, selected, cursor, select, extend } =
        useStore.getState();
      if (!snapshot || snapshot.items.length === 0) return;
      const ids = displayOrder(snapshot.items).map((i) => i.id);
      const at = cursor === null ? -1 : ids.indexOf(cursor);
      const move = (id: number) => (e.shiftKey ? extend(id) : select(id));
      switch (e.key) {
        case "ArrowDown":
          e.preventDefault();
          move(ids[Math.min(ids.length - 1, at + 1)]);
          break;
        case "ArrowUp":
          e.preventDefault();
          move(ids[at < 0 ? ids.length - 1 : Math.max(0, at - 1)]);
          break;
        case "Enter":
          if (selected.length > 0 && target?.tagName !== "BUTTON") {
            e.preventDefault();
            openVideos(selectedItems());
          }
          break;
        case "Backspace":
        case "Delete": {
          const items = selectedItems();
          if (items.length > 0) {
            e.preventDefault();
            removeVideos(items);
          }
          break;
        }
      }
    };
    window.addEventListener("keydown", onKey);
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    listen("select-all", () => useStore.getState().selectAll()).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      window.removeEventListener("keydown", onKey);
      cancelled = true;
      unlisten?.();
    };
  }, [active]);
}

/** Hides the web view's own right-click menu; rows show a native one. */
function useNoDefaultContextMenu() {
  useEffect(() => {
    const block = (e: MouseEvent) => {
      const target = e.target instanceof Element ? e.target : null;
      if (!target?.closest("input, textarea")) e.preventDefault();
    };
    window.addEventListener("contextmenu", block);
    return () => window.removeEventListener("contextmenu", block);
  }, []);
}

function isSettingsWindow(): boolean {
  return (
    new URLSearchParams(window.location.search).get("window") === "settings"
  );
}

/** The Settings window: the app-wide settings. */
function SettingsWindow({ theme }: { theme: string }) {
  const snapshot = useStore((s) => s.snapshot);
  useFitSettingsWindow(snapshot !== null);
  if (!snapshot) return <div className={theme} />;
  const busy =
    snapshot.running || snapshot.items.some((i) => i.status === "compressing");
  return (
    <div className={theme}>
      <TitleBar title="Tamp Settings" />
      <SettingsView
        settings={snapshot.settings}
        busy={busy}
        notificationsBlocked={snapshot.notifications === "denied"}
      />
    </div>
  );
}

/** Keeps the Settings window exactly as tall as its settings: on first
 * render (while still hidden) and whenever the
 * content changes, such as the "Videos are compressing" notice, the Custom
 * path field or text rewrapping at a new width. Never taller than the screen
 * allows; past that the settings scroll. */
function useFitSettingsWindow(ready: boolean) {
  useLayoutEffect(() => {
    if (!ready) return;
    const main = document.querySelector<HTMLElement>(".settings");
    const body = main?.querySelector<HTMLElement>(".settings-body");
    if (!main || !body) return;

    const fitToContent = () => {
      // The footer's auto top margin fills spare room, so add up the rows'
      // own heights rather than reading the body's.
      let content = 0;
      for (const child of Array.from(body.children)) {
        const style = getComputedStyle(child);
        content += child.getBoundingClientRect().height;
        if (!child.classList.contains("settings-foot")) {
          content += Number.parseFloat(style.marginTop) || 0;
        }
        content += Number.parseFloat(style.marginBottom) || 0;
      }
      const top = main.getBoundingClientRect().top;
      const wanted = Math.ceil(top + content);
      const height = Math.min(wanted, window.screen.availHeight);
      if (Math.abs(height - window.innerHeight) < 1) return;
      getCurrentWindow()
        .setSize(new LogicalSize(window.innerWidth, height))
        .catch(() => {});
    };

    const resizes = new ResizeObserver(fitToContent);
    const watchChildren = () => {
      resizes.disconnect();
      for (const child of Array.from(body.children)) resizes.observe(child);
    };
    // Rows coming and going (the notice) change what to watch.
    const rows = new MutationObserver(() => {
      watchChildren();
      fitToContent();
    });
    rows.observe(body, { childList: true });
    watchChildren();
    fitToContent();
    return () => {
      resizes.disconnect();
      rows.disconnect();
    };
  }, [ready]);
}

/** The main window: the queue. */
function MainWindow({ theme }: { theme: string }) {
  const snapshot = useStore((s) => s.snapshot);
  const dropping = useFileDrop();
  useNoDefaultContextMenu();
  const prompt = snapshot?.prompt ?? null;
  useQueueKeys(!prompt);

  if (!snapshot) return <div className={theme} />;
  const empty = snapshot.items.length === 0;

  return (
    <div className={theme}>
      <TitleBar />
      <main className="content" inert={prompt !== null}>
        {empty ? (
          <EmptyState dropping={dropping} />
        ) : (
          <QueueList items={snapshot.items} />
        )}
      </main>
      <Footer snapshot={snapshot} />
    </div>
  );
}

/** Shows this window once its first real frame has painted. Windows start
 * hidden so they don't flash white in dark mode. */
function useShowWhenReady(ready: boolean) {
  useEffect(() => {
    if (!ready) return;
    const frame = requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        getCurrentWindow()
          .show()
          .catch(() => {});
      }),
    );
    return () => cancelAnimationFrame(frame);
  }, [ready]);
}

export default function App() {
  const dark = useDarkMode();
  // The main window shows itself once painted. Settings is built hidden at
  // launch and shown by the app when you open it.
  const ready = useStore((s) => s.snapshot !== null) && !isSettingsWindow();
  useShowWhenReady(ready);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    connect().then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const theme = dark ? "w dark app" : "w app";
  return isSettingsWindow() ? (
    <SettingsWindow theme={theme} />
  ) : (
    <MainWindow theme={theme} />
  );
}
