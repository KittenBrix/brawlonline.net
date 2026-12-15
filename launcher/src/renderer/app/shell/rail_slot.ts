import { useSyncExternalStore } from "react";

/** A value parts of the shell share, that React components read with a hook and anything can set. */
function makeStore<T>(initial: T) {
  let value = initial;
  const listeners = new Set<() => void>();
  const set = (next: T) => {
    if (next === value) {
      return;
    }
    value = next;
    listeners.forEach((l) => l());
  };
  const subscribe = (l: () => void) => {
    listeners.add(l);
    return () => {
      listeners.delete(l);
    };
  };
  const useValue = () => useSyncExternalStore(subscribe, () => value);
  return { set, useValue, get: () => value };
}

const dock = makeStore<HTMLElement | null>(null);
const gamesList = makeStore(false);

/**
 * The chat bar's place for the players rail's buttons on a phone (usePhoneLayout), which it fills with createPortal:
 * set while the bar shows.
 */
export const setDockSlot = dock.set;
export const useDockSlot = dock.useValue;

/**
 * On a phone, whether the Games page's list of games lies open over the page: the chat bar's Mods button opens it (over
 * the page shown, phone_mods_popup.tsx), picking a game or a tap beside it closes it.
 */
export const setGamesListOpen = gamesList.set;
export const useGamesListOpen = gamesList.useValue;

const offlineGames = makeStore(0);
const offlineShown = makeStore(false);

/**
 * On a phone (Brawl Online test build), how many games the player added (Games page > Add game): with any, the chat
 * bar's Mods button turns into a green Games button while the games list is open, which shows those games instead.
 */
export const setOfflineGameCount = offlineGames.set;
export const useOfflineGameCount = offlineGames.useValue;
/** The open list shows the added games (to play offline) instead of the Games page's games. */
export const setOfflineGamesShown = offlineShown.set;
export const useOfflineGamesShown = offlineShown.useValue;
