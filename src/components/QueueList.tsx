import { convertFileSrc } from "@tauri-apps/api/core";
import {
  Fragment,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { api } from "../api";
import { dragOut } from "../dragOut";
import {
  displayOrder,
  fitStatus,
  middleEllipsis,
  shownName,
  statusText,
} from "../format";
import { DotsThreeIcon, StatusIcon } from "../icons";
import { showListMenu, showRowMenu } from "../rowMenu";
import { selectedItems, useStore } from "../store";
import type { Item } from "../types";

/** Space kept between the end of the name and the status text. */
const NAME_GAP = 12;

/** The width `text` takes when drawn like `like` (same font, size,
 * spacing and figures), measured with a hidden copy beside it. 0 where
 * nothing is laid out, as in tests. */
function textWidth(text: string, like: HTMLElement): number {
  const parent = like.parentElement;
  if (!parent) return 0;
  const probe = like.cloneNode(false) as HTMLElement;
  probe.removeAttribute("hidden");
  probe.removeAttribute("id");
  probe.setAttribute("aria-hidden", "true");
  probe.textContent = text;
  Object.assign(probe.style, {
    position: "absolute",
    visibility: "hidden",
    left: "0",
    top: "0",
    width: "auto",
    maxWidth: "none",
    whiteSpace: "pre",
    overflow: "visible",
  });
  parent.appendChild(probe);
  const width = probe.getBoundingClientRect().width;
  probe.remove();
  // Round up: a fraction of a pixel short still clips the last letter.
  return Math.ceil(width);
}

/** Which status text fits between the end of the name and the status icon
 * (the long text, the short one, or none), and the name to show: whole, or
 * shortened in the middle when even the icon alone leaves too little room.
 * Measured again when the row resizes or its text changes. */
function useRowFit(
  row: RefObject<HTMLDivElement | null>,
  nameEl: RefObject<HTMLSpanElement | null>,
  status: RefObject<HTMLSpanElement | null>,
  icon: RefObject<HTMLElement | null>,
  texts: { long: string; short: string; name: string },
) {
  const { long, short, name } = texts;
  const [fit, setFit] = useState<{
    status: "long" | "short" | "none";
    name: string;
  }>({ status: "long", name });
  useLayoutEffect(() => {
    const measure = () => {
      if (!row.current || !nameEl.current || !status.current || !icon.current) {
        return;
      }
      const nameFont = nameEl.current;
      const statusFont = status.current;
      const nameWidth = textWidth(name, nameFont);
      const longWidth = textWidth(long, statusFont);
      const shortWidth = textWidth(short, statusFont);
      const gap =
        Number.parseFloat(getComputedStyle(row.current).columnGap) || 0;
      const nameLeft = nameEl.current.getBoundingClientRect().left;
      // Where the text before the icon has to end.
      const end = icon.current.getBoundingClientRect().left - gap;
      const shown = fitStatus(
        end - nameLeft - nameWidth - NAME_GAP,
        longWidth,
        shortWidth,
      );
      const statusWidth =
        shown === "long" ? longWidth : shown === "short" ? shortWidth : 0;
      const nameRoom =
        end - nameLeft - (shown === "none" ? 0 : statusWidth + gap);
      const fitted = middleEllipsis(
        name,
        nameRoom,
        (t) => textWidth(t, nameFont) ?? 0,
      );
      setFit((old) =>
        old.status === shown && old.name === fitted
          ? old
          : { status: shown, name: fitted },
      );
    };
    measure();
    const observer = new ResizeObserver(measure);
    if (row.current) observer.observe(row.current);
    // Text measured before the font loaded is too narrow: measure again.
    document.fonts?.addEventListener("loadingdone", measure);
    return () => {
      observer.disconnect();
      document.fonts?.removeEventListener("loadingdone", measure);
    };
  }, [row, nameEl, status, icon, long, short, name]);

  // A last check after layout: the name must never be clipped. If it is,
  // give way one step (long → short → no status text), then shorten the
  // name to the room it really has.
  useLayoutEffect(() => {
    const el = nameEl.current;
    if (!el || el.scrollWidth <= el.clientWidth + 1) return;
    setFit((old) => {
      if (old.status === "long") return { ...old, status: "short" };
      if (old.status === "short") return { ...old, status: "none" };
      const fitted = middleEllipsis(name, el.clientWidth, (t) =>
        textWidth(t, el),
      );
      return fitted === old.name ? old : { ...old, name: fitted };
    });
  });
  return fit;
}

/** The thumbnail and the name of the file the row shows. */
function NameCell({
  name,
  shown,
  nameRef,
  thumbnail,
  onThumbPointerDown,
}: {
  name: string;
  /** The name as it fits: whole, or shortened in the middle. */
  shown: string;
  nameRef: RefObject<HTMLSpanElement | null>;
  thumbnail: string | null;
  onThumbPointerDown: (e: React.PointerEvent) => void;
}) {
  return (
    <div className="c-name">
      <div
        className="thumb"
        role="img"
        aria-label={name}
        onPointerDown={onThumbPointerDown}
      >
        {thumbnail && (
          <img src={convertFileSrc(thumbnail)} alt="" draggable={false} />
        )}
      </div>
      <span className="name" ref={nameRef}>
        {shown}
      </span>
    </div>
  );
}

function Row({
  item,
  selected,
  dragging,
  dropBefore,
  onPointerDown,
  onThumbPointerDown,
}: {
  item: Item;
  selected: boolean;
  dragging: boolean;
  dropBefore: boolean;
  onPointerDown: (e: React.PointerEvent, item: Item) => void;
  onThumbPointerDown: (e: React.PointerEvent, item: Item) => void;
}) {
  const text = statusText(item);
  const name = shownName(item);
  const rowRef = useRef<HTMLDivElement>(null);
  const nameRef = useRef<HTMLSpanElement>(null);
  const statusRef = useRef<HTMLSpanElement>(null);
  const iconRef = useRef<HTMLElement>(null);
  const fit = useRowFit(rowRef, nameRef, statusRef, iconRef, {
    ...text,
    name,
  });
  const className = [
    "row",
    item.status === "waiting" && "waiting drag",
    selected && "selected",
    dragging && "dragging",
    dropBefore && "drop-before",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    // biome-ignore lint/a11y/useFocusableInteractive: the list handles keyboard focus
    <div
      ref={rowRef}
      role="option"
      aria-selected={selected}
      data-id={item.id}
      className={className}
      title={text.long}
      onPointerDown={(e) => onPointerDown(e, item)}
      onDoubleClick={() => api.openItem(item.id)}
      onContextMenu={(e) => {
        e.preventDefault();
        // As in Finder: right-clicking a selected row acts on the whole
        // selection; any other row is selected on its own first.
        const { selected, select } = useStore.getState();
        if (!selected.includes(item.id)) select(item.id);
        showRowMenu(selectedItems());
      }}
    >
      <NameCell
        name={name}
        shown={fit.name}
        nameRef={nameRef}
        thumbnail={item.thumbnail}
        onThumbPointerDown={(e) => {
          e.stopPropagation();
          onThumbPointerDown(e, item);
        }}
      />
      {/* Hidden, not removed, when nothing fits: it still gives the font
          to measure with. */}
      <span className="c-txt" ref={statusRef} hidden={fit.status === "none"}>
        {fit.status === "short" ? text.short : text.long}
      </span>
      {item.status === "failed" ? (
        <button
          ref={iconRef as RefObject<HTMLButtonElement>}
          type="button"
          className="c-ic clickable"
          aria-label={`${text.long}. Try again`}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={() => api.retryItem(item.id)}
        >
          <StatusIcon item={item} />
        </button>
      ) : (
        <span
          ref={iconRef as RefObject<HTMLSpanElement>}
          className="c-ic"
          role="img"
          aria-label={text.long}
        >
          <StatusIcon item={item} />
        </span>
      )}
      <button
        type="button"
        className="more"
        aria-label={`Actions for ${name}`}
        aria-haspopup="menu"
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => {
          const { selected, select } = useStore.getState();
          if (!selected.includes(item.id)) select(item.id);
          const r = e.currentTarget.getBoundingClientRect();
          showRowMenu(selectedItems(), { x: r.left, y: r.bottom + 4 });
        }}
      >
        <DotsThreeIcon />
      </button>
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

  // Dragging a row's thumbnail out of the window drags its file (the new
  // one once done), as from Finder. As in Finder, pressing a row that's
  // already selected keeps the selection, so several can be dragged; a click
  // without a drag then selects just that row.
  const onThumbPointerDown = (e: React.PointerEvent, item: Item) => {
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
    store.select(item.id);
    if (item.status !== "waiting") return;
    const d = { id: item.id, startY: e.clientY, active: false, before: null };
    dragRef.current = d;
    setDrag(d);
  };

  const ordered = displayOrder(items);
  const waitingIds = ordered
    .filter((i) => i.status === "waiting")
    .map((i) => i.id);
  const firstWaiting = waitingIds[0];
  const showQueued =
    waitingIds.length > 0 && waitingIds.length < ordered.length;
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
      {ordered.map((item) => {
        const isDragTarget =
          drag?.active === true &&
          drag.id !== item.id &&
          drag.before === item.id;
        return (
          <Fragment key={item.id}>
            {showQueued && item.id === firstWaiting && (
              <div className="queued" role="presentation">
                Queued
              </div>
            )}
            <Row
              item={item}
              selected={isSelected.has(item.id)}
              dragging={drag?.active === true && drag.id === item.id}
              dropBefore={isDragTarget}
              onPointerDown={onRowPointerDown}
              onThumbPointerDown={onThumbPointerDown}
            />
          </Fragment>
        );
      })}
      {drag?.active && drag.before === null && drag.id !== lastWaiting && (
        <div className="drop-end" />
      )}
    </div>
  );
}
