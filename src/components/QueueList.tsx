import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api } from "../api";
import { dragOut } from "../dragOut";
import { rowLine, statusTip, type Tip } from "../format";
import { StatusIcon } from "../icons";
import { showListMenu, showRowMenu } from "../rowMenu";
import { selectedItems, useStore } from "../store";
import type { Item } from "../types";
import { usePresence } from "../usePresence";
import { clampToEdges } from "./Controls";

/** How long the pointer rests on a row before its details show. */
export const ROW_HOVER_MS = 500;

/** Status popover: centred on the pointer, above it when there's room and
 * below it otherwise. */
function StatusTip({
  tip,
  anchor,
  closing,
}: {
  tip: Tip;
  anchor: DOMRect;
  closing: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{
    top: number;
    left: number;
    above: boolean;
  } | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const height = el.offsetHeight;
    const width = el.offsetWidth;
    const titleBar = 40;
    const above = anchor.top - 8 - height;
    const fitsAbove = above >= titleBar + 4;
    // Anchored to the pointer (a zero-size rect), leave room for the cursor
    // when opening below it.
    const below = anchor.bottom + (anchor.height === 0 ? 20 : 8);
    const top = fitsAbove ? above : below;
    // Centred on the icon, and kept 8px inside the window on every side.
    setPos({
      top: clampToEdges(top, height, window.innerHeight),
      left: clampToEdges(
        (anchor.left + anchor.right) / 2 - width / 2,
        width,
        window.innerWidth,
      ),
      above: fitsAbove,
    });
  }, [anchor]);
  return (
    <div
      ref={ref}
      className={["tip", pos?.above && "above", closing && "closing"]
        .filter(Boolean)
        .join(" ")}
      role="tooltip"
      style={{
        position: "fixed",
        top: pos?.top ?? 0,
        left: pos?.left ?? 0,
        visibility: pos ? "visible" : "hidden",
      }}
    >
      <span>{tip.title}</span>
      {tip.body && <span className="tip-body">{tip.body}</span>}
      {tip.table?.map(([k, v]) => (
        <div className="kv" key={k}>
          <span>{k}</span>
          <span>{v}</span>
        </div>
      ))}
    </div>
  );
}

function Row({
  item,
  selected,
  dragging,
  dropBefore,
  onPointerDown,
}: {
  item: Item;
  selected: boolean;
  dragging: boolean;
  dropBefore: boolean;
  onPointerDown: (e: React.PointerEvent, item: Item) => void;
}) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const pointer = useRef({ x: 0, y: 0 });
  const hoverTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const trackPointer = (e: React.MouseEvent) => {
    pointer.current = { x: e.clientX, y: e.clientY };
  };
  // Hovering anywhere on the row shows the details near the pointer after a
  // short rest; hovering the status icon shows them straight away.
  const showTip = () => {
    clearTimeout(hoverTimer.current);
    const { x, y } = pointer.current;
    setAnchor(new DOMRect(x, y, 0, 0));
  };
  const showTipSoon = () => {
    clearTimeout(hoverTimer.current);
    hoverTimer.current = setTimeout(showTip, ROW_HOVER_MS);
  };
  const hideTip = () => {
    clearTimeout(hoverTimer.current);
    setAnchor(null);
  };
  useEffect(() => () => clearTimeout(hoverTimer.current), []);
  // The last anchor, so the tooltip can animate out after the pointer leaves.
  const lastAnchor = useRef<DOMRect | null>(null);
  if (anchor) lastAnchor.current = anchor;
  const presence = usePresence(anchor !== null);
  const shownAnchor = anchor ?? lastAnchor.current;
  const tip = statusTip(item);
  const className = [
    "row",
    item.status === "waiting" && "waiting",
    selected && "selected",
    dragging && "dragging",
    dropBefore && "drop-before",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    // biome-ignore lint/a11y/useFocusableInteractive: the list handles keyboard focus
    <div
      role="option"
      aria-selected={selected}
      data-id={item.id}
      className={className}
      onPointerDown={(e) => {
        hideTip();
        onPointerDown(e, item);
      }}
      onMouseEnter={(e) => {
        trackPointer(e);
        showTipSoon();
      }}
      onMouseMove={(e) => {
        trackPointer(e);
        // Restart the rest timer while the pointer moves, until it shows.
        if (!anchor) showTipSoon();
      }}
      onMouseLeave={hideTip}
      onWheel={hideTip}
      onDoubleClick={() => api.openItem(item.id)}
      onContextMenu={(e) => {
        hideTip();
        e.preventDefault();
        // As in Finder: right-clicking a selected row acts on the whole
        // selection; any other row is selected on its own first.
        const { selected, select } = useStore.getState();
        if (!selected.includes(item.id)) select(item.id);
        showRowMenu(selectedItems());
      }}
    >
      <div className="thumb">
        {item.thumbnail && (
          <img src={convertFileSrc(item.thumbnail)} alt="" draggable={false} />
        )}
      </div>
      <div className="txt">
        <div className="name" title={item.name}>
          {item.name}
        </div>
        <div className="meta">{rowLine(item)}</div>
      </div>
      <div className="right">
        {item.status === "failed" ? (
          <button
            type="button"
            className="status-icon clickable"
            aria-label={`${tip.title}. Try again`}
            onMouseEnter={(e) => {
              trackPointer(e);
              showTip();
            }}
            onFocus={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              pointer.current = { x: r.left + r.width / 2, y: r.top };
              showTip();
            }}
            onBlur={hideTip}
            onPointerDown={(e) => e.stopPropagation()}
            onClick={() => api.retryItem(item.id)}
          >
            <StatusIcon item={item} />
          </button>
        ) : (
          <span
            className="status-icon"
            role="img"
            aria-label={tip.title}
            onMouseEnter={(e) => {
              trackPointer(e);
              showTip();
            }}
          >
            <StatusIcon item={item} />
          </span>
        )}
      </div>
      {/* Outside the sliding track: a transformed parent would break
          position: fixed. */}
      {presence.mounted &&
        shownAnchor &&
        createPortal(
          <StatusTip
            tip={tip}
            anchor={shownAnchor}
            closing={presence.closing}
          />,
          document.querySelector(".w") ?? document.body,
        )}
    </div>
  );
}

interface Drag {
  id: number;
  startY: number;
  active: boolean;
  before: number | null;
}

export function QueueList({ items }: { items: Item[] }) {
  const selected = useStore((s) => s.selected);
  const cursor = useStore((s) => s.cursor);
  const isSelected = new Set(selected);
  const listRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const dragRef = useRef<Drag | null>(null);

  // Keep the row the arrow keys move from in view.
  useEffect(() => {
    if (cursor === null) return;
    listRef.current
      ?.querySelector(`[data-id="${cursor}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [cursor]);

  // Reordering waiting rows by dragging.
  useEffect(() => {
    if (!drag) return;
    const move = (e: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      if (!d.active && Math.abs(e.clientY - d.startY) < 4) return;
      const rows = Array.from(
        listRef.current?.querySelectorAll<HTMLElement>(".row.waiting") ?? [],
      );
      let before: number | null = null;
      for (const row of rows) {
        const rect = row.getBoundingClientRect();
        if (e.clientY < rect.top + rect.height / 2) {
          before = Number(row.dataset.id);
          break;
        }
      }
      const next = { ...d, active: true, before };
      dragRef.current = next;
      setDrag(next);
    };
    const up = () => {
      const d = dragRef.current;
      if (d?.active && d.before !== d.id) api.moveItem(d.id, d.before);
      dragRef.current = null;
      setDrag(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [drag]);

  // Dragging finished rows out of the window drags their compressed files,
  // as from Finder. As in Finder, pressing a row that's already selected
  // keeps the selection, so several can be dragged; a click without a drag
  // then selects just that row.
  const startDragOut = (e: React.PointerEvent, item: Item) => {
    const store = useStore.getState();
    const wasSelected = store.selected.includes(item.id);
    if (!wasSelected) store.select(item.id);
    const startX = e.clientX;
    const startY = e.clientY;
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    const move = (ev: PointerEvent) => {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 4) return;
      stop();
      dragOut(selectedItems(), item);
    };
    const up = () => {
      stop();
      if (wasSelected) useStore.getState().select(item.id);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const onRowPointerDown = (e: React.PointerEvent, item: Item) => {
    // Control-click is a right-click on a Mac: the context menu handles it.
    if (e.button !== 0 || e.ctrlKey) return;
    listRef.current?.focus({ preventScroll: true });
    const store = useStore.getState();
    if (e.shiftKey) {
      store.extend(item.id);
      return;
    }
    if (e.metaKey) {
      store.toggle(item.id);
      return;
    }
    if (item.status === "done") {
      startDragOut(e, item);
      return;
    }
    store.select(item.id);
    if (item.status !== "waiting") return;
    const d = { id: item.id, startY: e.clientY, active: false, before: null };
    dragRef.current = d;
    setDrag(d);
  };

  const waitingIds = items
    .filter((i) => i.status === "waiting")
    .map((i) => i.id);
  const lastWaiting = waitingIds[waitingIds.length - 1];

  return (
    <div
      ref={listRef}
      className={drag?.active ? "queue reordering" : "queue"}
      role="listbox"
      aria-label="Videos"
      aria-multiselectable
      tabIndex={0}
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) useStore.getState().select(null);
      }}
      onContextMenu={(e) => {
        if (e.target !== e.currentTarget) return;
        e.preventDefault();
        showListMenu();
      }}
    >
      {items.map((item) => {
        const isDragTarget =
          drag?.active === true &&
          drag.id !== item.id &&
          drag.before === item.id;
        return (
          <Row
            key={item.id}
            item={item}
            selected={isSelected.has(item.id)}
            dragging={drag?.active === true && drag.id === item.id}
            dropBefore={isDragTarget}
            onPointerDown={onRowPointerDown}
          />
        );
      })}
      {drag?.active && drag.before === null && drag.id !== lastWaiting && (
        <div className="drop-end" />
      )}
    </div>
  );
}
