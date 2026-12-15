import {
  type KeyboardEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import type { Option } from "../format";
import { ChevronDown, ChevronUp, TickIcon } from "../icons";
import { usePresence } from "../usePresence";

interface Placement {
  top: number;
  left: number;
  width: number;
  maxHeight: number;
  /** Opens upwards, so it grows from its bottom edge. */
  above: boolean;
}

const MENU_WIDTH = 264;
const EDGE = 8;
const GAP = 8;

/** Keeps a popover of `size` at least EDGE (8px) inside the window, so its
 * border never meets the window's edge. */
export function clampToEdges(
  start: number,
  size: number,
  limit: number,
): number {
  return Math.min(Math.max(EDGE, start), Math.max(EDGE, limit - EDGE - size));
}

/** Where the menu goes, in window coordinates: below the button if it fits,
 * otherwise on whichever side has more room, scrolling if it still doesn't
 * fit. Centred on the button and kept 8px inside the window. */
export function placeMenu(
  button: { top: number; bottom: number; left: number; right: number },
  menuHeight: number,
  viewport: { width: number; height: number },
): Placement {
  const width = Math.min(MENU_WIDTH, viewport.width - EDGE * 2);
  const centre = (button.left + button.right) / 2;
  const left = clampToEdges(centre - width / 2, width, viewport.width);
  const below = viewport.height - EDGE - (button.bottom + GAP);
  const above = button.top - GAP - EDGE;
  if (menuHeight <= below || below >= above) {
    return {
      top: button.bottom + GAP,
      left,
      width,
      maxHeight: below,
      above: false,
    };
  }
  const height = Math.min(menuHeight, above);
  return {
    top: button.top - GAP - height,
    left,
    width,
    maxHeight: above,
    above: true,
  };
}

/** Custom dropdown: each option has a name (with "(default)" on the default
 * one), an optional description and a tick when selected. The menu floats over the
 * whole window, so nothing around the button can crop it. */
export function Dropdown<T extends string | number>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
}) {
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<Placement | null>(null);
  const [highlight, setHighlight] = useState(0);
  const wrapRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const current = options.find((o) => o.value === value) ?? options[0];

  const reposition = useCallback(() => {
    const button = buttonRef.current?.getBoundingClientRect();
    const menu = menuRef.current;
    if (!button || !menu) return;
    // scrollHeight is the full content height even while capped; add the border.
    const height = menu.scrollHeight + 2;
    setPlace(
      placeMenu(button, height, {
        width: window.innerWidth,
        height: window.innerHeight,
      }),
    );
  }, []);

  const presence = usePresence(open);

  useLayoutEffect(() => {
    // Keep the last placement while the menu animates out.
    if (!open) return;
    setHighlight(
      Math.max(
        0,
        options.findIndex((o) => o.value === value),
      ),
    );
    reposition();
    menuRef.current?.focus({ preventScroll: true });
    menuRef.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
    // Follow the button if the Settings panel scrolls or the window resizes.
    window.addEventListener("resize", reposition);
    window.addEventListener("scroll", reposition, true);
    return () => {
      window.removeEventListener("resize", reposition);
      window.removeEventListener("scroll", reposition, true);
    };
  }, [open, options, value, reposition]);

  useEffect(() => {
    if (!open) return;
    const close = (e: PointerEvent) => {
      const target = e.target as Node;
      if (
        !wrapRef.current?.contains(target) &&
        !menuRef.current?.contains(target)
      ) {
        setOpen(false);
      }
    };
    window.addEventListener("pointerdown", close);
    return () => window.removeEventListener("pointerdown", close);
  }, [open]);

  const pick = (option: Option<T>) => {
    onChange(option.value);
    setOpen(false);
    buttonRef.current?.focus();
  };

  const onMenuKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
      buttonRef.current?.focus();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setHighlight((h) => Math.min(options.length - 1, h + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setHighlight((h) => Math.max(0, h - 1));
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      pick(options[highlight]);
    }
  };

  // Inside the themed window root, so the colour tokens still apply.
  const layer = wrapRef.current?.closest(".w") ?? document.body;

  return (
    <div className="dropdown" ref={wrapRef}>
      <button
        ref={buttonRef}
        type="button"
        className="qbtn"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <span className="qbtn-value">{current.name}</span>
        <ChevronDown />
      </button>
      {presence.mounted &&
        createPortal(
          <div
            ref={menuRef}
            className={[
              "qmenu floating",
              place?.above && "above",
              presence.closing && "closing",
            ]
              .filter(Boolean)
              .join(" ")}
            role="listbox"
            aria-label={label}
            tabIndex={-1}
            onKeyDown={onMenuKey}
            style={{
              top: place?.top ?? 0,
              left: place?.left ?? 0,
              width: place?.width ?? MENU_WIDTH,
              maxHeight: place?.maxHeight,
              visibility: place ? "visible" : "hidden",
            }}
          >
            {options.map((option, i) => (
              <button
                key={String(option.value)}
                type="button"
                role="option"
                aria-selected={option.value === value}
                className={i === highlight ? "qopt is-highlight" : "qopt"}
                onPointerEnter={() => setHighlight(i)}
                onClick={() => pick(option)}
              >
                <span className="qtick">
                  {option.value === value && <TickIcon />}
                </span>
                <span className="qopt-text">
                  <span className="qopt-head">
                    <span className="qopt-name">{option.name}</span>
                  </span>
                  {option.description && (
                    <span className="qopt-desc">{option.description}</span>
                  )}
                </span>
              </button>
            ))}
          </div>,
          layer,
        )}
    </div>
  );
}

/** Number input with the custom stepper. Values outside min–max snap to the
 * limit when committed. */
export function NumberInput({
  id,
  value,
  min,
  max,
  onChange,
}: {
  id: string;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const clamp = (n: number) => Math.min(max, Math.max(min, Math.round(n)));
  const commit = () => {
    const n = Number(text);
    const next = Number.isFinite(n) && text.trim() !== "" ? clamp(n) : value;
    setText(String(next));
    if (next !== value) onChange(next);
  };
  return (
    <div className="numw">
      <input
        id={id}
        className="num"
        type="number"
        inputMode="numeric"
        min={min}
        max={max}
        step={1}
        value={text}
        onChange={(e) => {
          setText(e.currentTarget.value);
          const n = Number(e.currentTarget.value);
          if (Number.isInteger(n) && n >= min && n <= max) onChange(n);
        }}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit();
        }}
      />
      <div className="step">
        <button
          type="button"
          tabIndex={-1}
          aria-label="Increase"
          disabled={value >= max}
          onClick={() => onChange(clamp(value + 1))}
        >
          <ChevronUp />
        </button>
        <button
          type="button"
          tabIndex={-1}
          aria-label="Decrease"
          disabled={value <= min}
          onClick={() => onChange(clamp(value - 1))}
        >
          <ChevronDown />
        </button>
      </div>
    </div>
  );
}

export function Toggle({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <input
      className="tg"
      type="checkbox"
      role="switch"
      aria-label={label}
      aria-checked={checked}
      checked={checked}
      onChange={(e) => onChange(e.currentTarget.checked)}
    />
  );
}

/** A one-line text field that saves when you leave it or press Return. An
 * empty value goes back to `fallback`. */
export function TextInput({
  id,
  value,
  fallback,
  onChange,
}: {
  id: string;
  value: string;
  fallback: string;
  onChange: (value: string) => void;
}) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  const commit = () => {
    const next = text.trim() === "" ? fallback : text.trim();
    setText(next);
    if (next !== value) onChange(next);
  };
  return (
    <input
      id={id}
      className="text"
      type="text"
      spellCheck={false}
      autoCorrect="off"
      autoCapitalize="off"
      value={text}
      onChange={(e) => setText(e.currentTarget.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setText(value);
      }}
    />
  );
}
