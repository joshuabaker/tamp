import { convertFileSrc } from "@tauri-apps/api/core";
import { Fragment, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { dragOut } from "../dragOut";
import { displayOrder, shownName, statusText } from "../format";
import { DotsThreeIcon, StatusIcon } from "../icons";
import { showListMenu, showRowMenu } from "../rowMenu";
import { selectedItems, useStore } from "../store";
import type { Item } from "../types";
import { TextMorph } from "./TextMorph";

/** The thumbnail and the name of the file the row shows. When a video
 * finishes, the name morphs into the new file's. */
function NameCell({
  name,
  thumbnail,
  onThumbPointerDown,
}: {
  name: string;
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
      <TextMorph className="name" text={name} />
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
        thumbnail={item.thumbnail}
        onThumbPointerDown={(e) => {
          e.stopPropagation();
          onThumbPointerDown(e, item);
        }}
      />
      <TextMorph className="c-txt short" text={text.short} />
      <TextMorph className="c-txt long" text={text.long} />
      {item.status === "failed" ? (
        <button
          type="button"
          className="c-ic clickable"
          aria-label={`${text.long}. Try again`}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={() => api.retryItem(item.id)}
        >
          <StatusIcon item={item} />
        </button>
      ) : (
        <span className="c-ic" role="img" aria-label={text.long}>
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
