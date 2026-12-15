import { useEffect, useState } from "react";

/** How long popovers take to scale and fade in or out. Match app.css. */
export const POPOVER_MS = 120;

/** Keeps a popover mounted while it animates out. `closing` is true during
 * that time, so it can play its exit animation. */
export function usePresence(show: boolean, ms = POPOVER_MS) {
  const [mounted, setMounted] = useState(show);
  useEffect(() => {
    if (show) {
      setMounted(true);
      return;
    }
    // With reduced motion there's no exit animation to wait for.
    const reduce = window.matchMedia(
      "(prefers-reduced-motion: reduce)",
    ).matches;
    const timer = setTimeout(() => setMounted(false), reduce ? 0 : ms);
    return () => clearTimeout(timer);
  }, [show, ms]);
  return { mounted: show || mounted, closing: !show && mounted };
}
