import { useSyncExternalStore } from "react";

/**
 * A place in the folded players rail, under its chat button, that a page can fill (React's createPortal): on a phone
 * the Games page puts its games there instead of a sidebar of their own, so the rooms get the page's width. The rail
 * sets it while it is folded (null while it is open or gone).
 */
let slot: HTMLElement | null = null;
const listeners = new Set<() => void>();

export function setRailSlot(el: HTMLElement | null) {
  if (el === slot) {
    return;
  }
  slot = el;
  listeners.forEach((l) => l());
}

export function useRailSlot(): HTMLElement | null {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => slot,
  );
}
