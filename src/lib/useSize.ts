import { useLayoutEffect, useState, type RefObject } from "react";

/** The element's client size, kept current with a ResizeObserver (canvas, plots, s-plane). The
 *  element may come and go (a panel that shows it only with something to show): it is followed. */
export function useSize(ref: RefObject<Element | null>) {
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [el, setEl] = useState<Element | null>(null);
  useLayoutEffect(() => setEl(ref.current));
  useLayoutEffect(() => {
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  }, [el]);
  return size;
}
