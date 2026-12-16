import { type ReactNode, useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { canCleanUp, footerStatus, mainAction } from "../format";
import { BroomIcon, GearIcon, PlusIcon } from "../icons";
import type { Snapshot } from "../types";
import { usePresence } from "../usePresence";

/** Show and hide transitions for footer buttons, in milliseconds. */
const REVEAL_MS = 300;
/** Each of the two steps: making or closing space, and fading. */
const STEP = `${REVEAL_MS / 2}ms`;

/** Fades a footer button in and out, and opens or closes its space at the
 * same speed so the buttons beside it slide over. While it fades out it
 * looks the same but its clicks do nothing: `children` gets `leaving`. */
function Reveal({
  show,
  gapBefore,
  children,
}: {
  show: boolean;
  /** Include the 8px gap on its left in the space it takes. */
  gapBefore?: boolean;
  children: (leaving: boolean) => ReactNode;
}) {
  const presence = usePresence(show, REVEAL_MS);
  const [width, setWidth] = useState(0);
  const [entered, setEntered] = useState(false);

  // Track the content's width, so label changes (Start → Pause) slide too.
  // A ref callback, so it re-attaches whenever the button is mounted again.
  const inner = useCallback((el: HTMLSpanElement | null) => {
    if (!el) return;
    // The gap is padding on the wrapper (content-box), so don't count it here.
    const measure = () => setWidth(el.offsetWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Start collapsed and transparent, then open on the next frame.
  useEffect(() => {
    if (!show) {
      setEntered(false);
      return;
    }
    const frame = requestAnimationFrame(() => setEntered(true));
    return () => cancelAnimationFrame(frame);
  }, [show]);

  if (!presence.mounted) return null;
  const open = show && entered;
  return (
    <span
      className="reveal"
      style={{
        width: open ? width : 0,
        opacity: open ? 1 : 0,
        // Shrinks slightly while hidden, growing in as it appears.
        transform: open ? "scale(1)" : "scale(0.95)",
        // In two steps: showing makes space, then fades in; hiding fades
        // out, then closes the space.
        transition: open
          ? `width ${STEP} ease, opacity ${STEP} ease ${STEP}, transform ${STEP} ease ${STEP}`
          : `opacity ${STEP} ease, transform ${STEP} ease, width ${STEP} ease ${STEP}`,
        paddingLeft: gapBefore ? 8 : 0,
      }}
    >
      <span ref={inner} className="reveal-inner">
        {children(presence.closing)}
      </span>
    </span>
  );
}

/** 40px title bar. The traffic lights are native; the whole bar drags. */
export function TitleBar({ title = "Tamp" }: { title?: string }) {
  return (
    <div className="tbar" data-tauri-drag-region>
      <span className="tbar-title">{title}</span>
    </div>
  );
}

/** The Start/Pause button: one button whose label and colours change in
 * place. Both labels share a grid cell, so it's always as wide as the
 * longer one; the shown label fades and scales in, the other out. Its fill,
 * border and text glide between primary (Start) and secondary (Pause). */
const MAIN_LABELS = ["Start", "Pause"] as const;

function MainButton({
  label,
  primary,
  onClick,
}: {
  label: string;
  primary: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={primary ? "main-btn is-primary" : "main-btn is-secondary"}
      aria-label={label}
      onClick={onClick}
    >
      <span className="main-btn-labels" aria-hidden="true">
        {MAIN_LABELS.map((text) => (
          <span key={text} className={text === label ? "on" : "off"}>
            {text}
          </span>
        ))}
      </span>
    </button>
  );
}

export function Footer({ snapshot }: { snapshot: Snapshot }) {
  const main = mainAction(snapshot);
  const onMain = () => {
    if (main.action === "start") api.start();
    if (main.action === "pause") api.pause();
    if (main.action === "resume") api.resume();
  };
  return (
    <footer className="bbar" data-tauri-drag-region>
      <div className="bbar-left" data-tauri-drag-region>
        <button
          type="button"
          className="ib"
          aria-label="Settings"
          title="Settings (⌘,)"
          onClick={() => api.openSettings()}
        >
          <GearIcon />
        </button>
        <button
          type="button"
          className="ib"
          aria-label="Add videos…"
          title="Add videos… ⌘O"
          onClick={() => api.chooseFiles()}
        >
          <PlusIcon />
        </button>
      </div>
      <div
        className="status"
        title={snapshot.toolsError ?? undefined}
        data-tauri-drag-region
      >
        {footerStatus(snapshot)}
      </div>
      <div className="bbar-right" data-tauri-drag-region>
        {/* Clean up: only when there's something finished to clear. */}
        <Reveal show={canCleanUp(snapshot.items)}>
          {(leaving) => (
            <button
              type="button"
              className="ib"
              aria-label="Clean up"
              title="Clean up ⌘⇧⌫"
              onClick={() => {
                if (!leaving) api.cleanUp();
              }}
            >
              <BroomIcon />
            </button>
          )}
        </Reveal>
        {/* Hidden when there's nothing to compress. */}
        <Reveal show={main.action !== null} gapBefore>
          {(leaving) => (
            <MainButton
              label={main.label}
              primary={main.primary}
              onClick={() => {
                if (!leaving) onMain();
              }}
            />
          )}
        </Reveal>
      </div>
    </footer>
  );
}
