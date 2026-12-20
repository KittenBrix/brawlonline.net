// page_slot.tsx - puts an Android-only part inside one of upstream's pages without editing the page's file (README.md
// beside this file): children render in a <span> added as the last child of the page's element with that class.
import React from "react";
import { createPortal } from "react-dom";

type PageSlotProps = {
  /** The element's class: a CSS module's class as this bundle names it, "<file>__<class>" (play_page__head). */
  into: string;
  /** The added <span>'s class (phone.css styles it). */
  className?: string;
  children: React.ReactNode;
};

/**
 * Renders children as the last child of the page's element of class `into` while it is on screen. The page's own
 * React keeps its elements; one it adds at the end later goes before the slot again, so the slot stays last, where the
 * page's file had the part. A class the page no longer has shows nothing (and says so in the log once);
 * check_phone_layout.mjs reports that before a release.
 */
export function PageSlot({ into, className, children }: PageSlotProps) {
  const [host, setHost] = React.useState<HTMLElement | null>(null);
  React.useLayoutEffect(() => {
    const span = document.createElement("span");
    if (className) {
      span.className = className;
    }
    let target: Element | null = null;
    const place = () => {
      // Little work per change while the slot is in place: the element looked for again only once it left the page.
      if (!target || !target.isConnected) {
        target = document.querySelector(`.${into}`);
      }
      if (!target) {
        return;
      }
      if (target.lastElementChild !== span) {
        target.appendChild(span);
      }
      setHost(span);
    };
    const observer = new MutationObserver(place);
    observer.observe(document.body, { childList: true, subtree: true });
    place();
    const warned = window.setTimeout(() => {
      if (!target) {
        console.warn(`[phone layout] no .${into} on this page: its Android part is not shown`);
      }
    }, 5000);
    return () => {
      window.clearTimeout(warned);
      observer.disconnect();
      span.remove();
    };
  }, [into, className]);
  return host ? createPortal(children, host) : null;
}
