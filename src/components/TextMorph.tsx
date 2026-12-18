import { useEffect, useLayoutEffect, useRef, useState } from "react";

/** How long a text change takes, and its ease (as torph's defaults). */
export const MORPH_MS = 400;
const EASE = "cubic-bezier(0.19, 1, 0.22, 1)";

interface Glyph {
  key: number;
  ch: string;
  /** Leaving: kept until its fade ends, drawn where it was. */
  exit?: boolean;
}

function splitText(text: string): string[] {
  return Array.from(text);
}

/** Pairs old and new characters that stay (a longest common subsequence),
 * so they slide to their new places instead of being redrawn. */
function matchGlyphs(old: Glyph[], next: string[]): (number | null)[] {
  const n = old.length;
  const m = next.length;
  const table = Array.from({ length: n + 1 }, () =>
    new Array<number>(m + 1).fill(0),
  );
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      table[i][j] =
        old[i].ch === next[j]
          ? table[i + 1][j + 1] + 1
          : Math.max(table[i + 1][j], table[i][j + 1]);
    }
  }
  const keys: (number | null)[] = new Array(m).fill(null);
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (old[i].ch === next[j]) {
      keys[j] = old[i].key;
      i++;
      j++;
    } else if (table[i + 1][j] >= table[i][j + 1]) {
      i++;
    } else {
      j++;
    }
  }
  return keys;
}

function reducedMotion(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/** Text that morphs when it changes, in the spirit of torph: characters
 * that stay slide to their new places, new ones rise and fade in, and
 * removed ones rise and fade out. With Reduce Motion on it just changes. */
export function TextMorph({
  text,
  className,
}: {
  text: string;
  className?: string;
}) {
  const nextKey = useRef(0);
  const newKey = () => nextKey.current++;
  const [glyphs, setGlyphs] = useState<Glyph[]>(() =>
    splitText(text).map((ch) => ({ key: newKey(), ch })),
  );
  const box = useRef<HTMLSpanElement>(null);
  /** Where each character was on screen before the change. */
  const before = useRef(new Map<number, DOMRect>());
  const shown = useRef(text);

  if (shown.current !== text) {
    shown.current = text;
    const live = glyphs.filter((g) => !g.exit);
    const next = splitText(text);
    const animate = !reducedMotion() && box.current !== null;
    const keys = matchGlyphs(live, next);
    const kept = new Set(keys.filter((k): k is number => k !== null));
    // Measured now, while the old text is still on screen.
    before.current = new Map();
    for (const el of box.current?.querySelectorAll<HTMLElement>("[data-k]") ??
      []) {
      before.current.set(Number(el.dataset.k), el.getBoundingClientRect());
    }
    const entering = next.map((ch, i) => ({
      key: keys[i] ?? newKey(),
      ch,
    }));
    const leaving = animate
      ? live.filter((g) => !kept.has(g.key)).map((g) => ({ ...g, exit: true }))
      : [];
    setGlyphs([...entering, ...leaving]);
  }

  useLayoutEffect(() => {
    const el = box.current;
    const was = before.current;
    if (!el || was.size === 0) return;
    before.current = new Map();
    const boxRect = el.getBoundingClientRect();
    const timing = { duration: MORPH_MS, easing: EASE };
    for (const span of el.querySelectorAll<HTMLElement>("[data-k]")) {
      if (typeof span.animate !== "function") continue;
      const old = was.get(Number(span.dataset.k));
      if (span.dataset.exit) {
        if (!old) continue;
        span.style.left = `${old.left - boxRect.left}px`;
        span.animate(
          [
            { opacity: 1, transform: "none" },
            { opacity: 0, transform: "translateY(-0.35em)" },
          ],
          { ...timing, fill: "forwards" },
        );
      } else if (old) {
        const dx = old.left - span.getBoundingClientRect().left;
        if (Math.abs(dx) > 0.5) {
          span.animate(
            [{ transform: `translateX(${dx}px)` }, { transform: "none" }],
            timing,
          );
        }
      } else {
        span.animate(
          [
            { opacity: 0, transform: "translateY(0.35em)" },
            { opacity: 1, transform: "none" },
          ],
          timing,
        );
      }
    }
  });

  // Leaving characters go once their fade has run.
  useEffect(() => {
    if (!glyphs.some((g) => g.exit)) return;
    const timer = setTimeout(
      () => setGlyphs((gs) => gs.filter((g) => !g.exit)),
      MORPH_MS,
    );
    return () => clearTimeout(timer);
  }, [glyphs]);

  return (
    <span ref={box} className={["morph", className].filter(Boolean).join(" ")}>
      <span className="morph-sr">{text}</span>
      {glyphs.map((g) => (
        <span
          key={g.key}
          data-k={g.key}
          data-exit={g.exit ? "" : undefined}
          className={g.exit ? "morph-ch morph-exit" : "morph-ch"}
          aria-hidden="true"
        >
          {g.ch}
        </span>
      ))}
    </span>
  );
}
