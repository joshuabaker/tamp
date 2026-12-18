import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { Option } from "../format";
import { ChevronDown, ChevronUp } from "../icons";

/** Custom dropdown button whose menu is native: a macOS pop-up menu with
 * the selected option over the button, each option's description as muted
 * help text under its name, and a tick on the selected one. */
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
  const buttonRef = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const current = options.find((o) => o.value === value) ?? options[0];

  const show = async () => {
    const button = buttonRef.current?.getBoundingClientRect();
    if (!button || open) return;
    setOpen(true);
    try {
      const index = await api.chooseOption({
        options: options.map((o) => ({
          title: o.name,
          subtitle: o.description ?? null,
        })),
        selected: Math.max(
          0,
          options.findIndex((o) => o.value === value),
        ),
        x: button.left,
        y: button.top,
        width: button.width,
      });
      const chosen = index === null ? undefined : options[index];
      if (chosen && chosen.value !== value) onChange(chosen.value);
    } finally {
      setOpen(false);
      buttonRef.current?.focus();
    }
  };

  return (
    <div className="dropdown">
      <button
        ref={buttonRef}
        type="button"
        className="qbtn"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={show}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            show();
          }
        }}
      >
        <span className="qbtn-value">{current.name}</span>
        <ChevronDown />
      </button>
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
  decimals = false,
  onChange,
}: {
  id: string;
  value: number;
  min: number;
  max: number;
  /** Accept fractions such as 0.01, not only whole numbers. */
  decimals?: boolean;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const whole = (n: number) => (decimals ? n : Math.round(n));
  const clamp = (n: number) => Math.min(max, Math.max(min, whole(n)));
  const valid = (n: number) =>
    (decimals ? Number.isFinite(n) : Number.isInteger(n)) &&
    n >= min &&
    n <= max;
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
        inputMode={decimals ? "decimal" : "numeric"}
        min={min}
        max={max}
        step={decimals ? "any" : 1}
        value={text}
        onChange={(e) => {
          setText(e.currentTarget.value);
          const text = e.currentTarget.value;
          const n = Number(text);
          if (text.trim() !== "" && valid(n)) onChange(n);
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
          onClick={() => onChange(clamp(Math.floor(value) + 1))}
        >
          <ChevronUp />
        </button>
        <button
          type="button"
          tabIndex={-1}
          aria-label="Decrease"
          disabled={value <= min}
          onClick={() => onChange(clamp(Math.ceil(value) - 1))}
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
