import { useSyncExternalStore } from "react";

/**
 * A place another part of the shell fills (React's createPortal), as an element that comes and goes with its owner.
 */
function makeSlot() {
  let slot: HTMLElement | null = null;
  const listeners = new Set<() => void>();
  const set = (el: HTMLElement | null) => {
    if (el === slot) {
      return;
    }
    slot = el;
    listeners.forEach((l) => l());
  };
  const subscribe = (l: () => void) => {
    listeners.add(l);
    return () => {
      listeners.delete(l);
    };
  };
  const useSlot = () => useSyncExternalStore(subscribe, () => slot);
  return { set, useSlot };
}

const rail = makeSlot();
const dock = makeSlot();

/**
 * The players rail's place for a page's own buttons, under its chat button (in the chat bar on a phone): the Games page
 * puts its games there on a phone instead of a sidebar of their own, so the rooms get the page's width. Set while the
 * rail shows its buttons (null while its panel is open on the desktop, or gone).
 */
export const setRailSlot = rail.set;
export const useRailSlot = rail.useSlot;

/** The chat bar's place for the players rail's buttons on a phone (usePhoneLayout), after its Messages button. */
export const setDockSlot = dock.set;
export const useDockSlot = dock.useSlot;
