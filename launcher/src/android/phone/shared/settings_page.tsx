// settings_page.tsx - Settings in the phone apps (README.md beside this file): upstream's page, and on a phone held
// upright a page of its own, with tabs. The phone bundles use this module wherever the app imports
// @/pages/settings/settings_page; this file's own import of it is upstream's.
//
// copy-of: renderer/pages/settings/settings_page.tsx Section f0ceb958
// copy-of: renderer/pages/settings/settings_page.tsx sectionHasResults e750e873
import ClearRoundedIcon from "@mui/icons-material/ClearRounded";
import CloseIcon from "@mui/icons-material/Close";
import SearchRoundedIcon from "@mui/icons-material/SearchRounded";
import IconButton from "@mui/material/IconButton";
import { clsx } from "clsx";
import React from "react";
import { useLocation } from "react-router-dom";

import { BuildInfo } from "@/components/build_info/build_info";
import hintStyles from "@/lib/emissary/emissary_hint.module.css";
import { useEmissaryHintGlows } from "@/lib/emissary/use_emissary_hint";
import { useMousetrap } from "@/lib/hooks/use_mousetrap";
import { usePhoneLayout } from "@/lib/hooks/use_phone_layout";
import { useSettingsModal } from "@/lib/hooks/use_settings_modal";
import { useTabMemory } from "@/lib/hooks/use_tab_memory";
import { flashesBrawlback } from "@/pages/settings/addons_settings/paths";
import { SETTINGS_GROUP, SETTINGS_SECTION, SETTINGS_TARGETS, settingsSectionId } from "@/pages/settings/paths";
import { searchMatches, SettingsSearchContext } from "@/pages/settings/settings_kit";
import { SettingsPage as UpstreamSettingsPage } from "@/pages/settings/settings_page";
import { SettingsPageMessages as Messages } from "@/pages/settings/settings_page.messages";
import styles from "@/pages/settings/settings_page.module.css";
import type { SettingsEntry, SettingsSection } from "@/pages/settings/types";
import { isSettingsAction } from "@/pages/settings/types";

import { PhoneMessages } from "./phone.messages";

const TAB_MEMORY_KEY = "settings";

/** A phone held upright gets tabs across the top; anything wider, upstream's index and one scrolling page. */
export const SettingsPage = React.memo(function SettingsPage({ entries }: { entries: SettingsEntry[] }) {
  return usePhoneLayout() ? <PhoneSettingsPage entries={entries} /> : <UpstreamSettingsPage entries={entries} />;
});

const Section = React.memo(function Section({
  section,
  query,
  hidden,
}: {
  section: SettingsSection;
  query: string;
  hidden: boolean;
}) {
  // Its name has the search's words: all of it shows.
  const showAll = query !== "" && searchMatches(section.name(), query);
  const search = React.useMemo(() => ({ query, showAll }), [query, showAll]);
  return (
    <section
      className={styles.section}
      id={settingsSectionId(section.id)}
      data-settings-section={section.id}
      hidden={hidden}
    >
      <h2 className={styles.sectionTitle}>
        {section.icon}
        {section.name()}
      </h2>
      <SettingsSearchContext.Provider value={search}>
        {section.bands.map((band, i) =>
          "full" in band ? (
            <div key={i}>{band.full}</div>
          ) : (
            <div key={i} className={styles.columns}>
              <div className={styles.column}>{band.left}</div>
              <div className={styles.column}>{band.right}</div>
            </div>
          ),
        )}
      </SettingsSearchContext.Provider>
    </section>
  );
});

/** Whether a section has something for the search: its name, a group's name, or a row. */
const sectionHasResults = (section: SettingsSection, query: string) => {
  if (searchMatches(section.name(), query)) {
    return true;
  }
  const element = document.getElementById(settingsSectionId(section.id));
  if (!element) {
    return false;
  }
  return Array.from(element.querySelectorAll("[data-setting-group-title], [data-setting-row]")).some((part) =>
    searchMatches(part.textContent, query),
  );
};

/** Past this many pixels sideways (and mostly sideways), a swipe on the page goes to the next or previous tab. */
const SWIPE_PX = 60;

/**
 * Settings on a phone held upright: the sections as tabs across the top (scrolling sideways, a bar sliding under the one
 * shown), one section at a time under them, sliding in from the side it is on; a swipe sideways changes tab. The search
 * shows every section with a match, one under another, as on the desktop.
 */
const PhoneSettingsPage = React.memo(function PhoneSettingsPage({ entries }: { entries: SettingsEntry[] }) {
  const sections = React.useMemo(
    () => entries.filter((entry): entry is SettingsSection => !isSettingsAction(entry)),
    [entries],
  );
  const { close } = useSettingsModal();
  const location = useLocation();
  const addonsGlows = useEmissaryHintGlows();
  const setLastTab = useTabMemory((s) => s.setLastTab);

  const [active, setActive] = React.useState(() => {
    const last = useTabMemory.getState().lastTab[TAB_MEMORY_KEY];
    return sections.some((s) => s.id === last) ? last : sections[0]?.id ?? "";
  });
  const [direction, setDirection] = React.useState<"left" | "right">("left");
  const [typed, setTyped] = React.useState("");
  const [searchOpen, setSearchOpen] = React.useState(false);
  const query = typed.trim().toLowerCase();
  const [found, setFound] = React.useState<ReadonlySet<string> | null>(null);

  const tabsRef = React.useRef<HTMLDivElement>(null);
  const pageRef = React.useRef<HTMLDivElement>(null);
  const searchInput = React.useRef<HTMLInputElement>(null);
  const [bar, setBar] = React.useState({ left: 0, width: 0 });

  const show = React.useCallback(
    (id: string) => {
      setActive((current) => {
        if (id === current) {
          return current;
        }
        const from = sections.findIndex((s) => s.id === current);
        const to = sections.findIndex((s) => s.id === id);
        setDirection(to > from ? "left" : "right");
        return id;
      });
      if (pageRef.current) {
        pageRef.current.scrollTop = 0;
      }
    },
    [sections],
  );

  // A link's part ("/settings/addons"): its section's tab, then the part itself.
  React.useLayoutEffect(() => {
    const path = location.pathname.replace(/^\/settings\/?/, "").split("/")[0];
    const target = flashesBrawlback(location.state) ? SETTINGS_GROUP.brawlback : SETTINGS_TARGETS[path];
    if (!target) {
      return;
    }
    const element = document.getElementById(target);
    const section = element?.closest<HTMLElement>("[data-settings-section]")?.dataset.settingsSection;
    if (section) {
      show(section);
      window.setTimeout(() => element?.scrollIntoView?.({ behavior: "smooth", block: "start" }), 320);
    }
  }, [location.key, location.pathname, location.state, show]);

  React.useEffect(() => {
    if (active) {
      setLastTab(TAB_MEMORY_KEY, active);
    }
  }, [active, setLastTab]);

  React.useLayoutEffect(() => {
    setFound(query === "" ? null : new Set(sections.filter((s) => sectionHasResults(s, query)).map((s) => s.id)));
  }, [query, sections]);

  // The bar under the tab shown, and that tab scrolled into the middle of the strip.
  React.useLayoutEffect(() => {
    const strip = tabsRef.current;
    const tab = strip?.querySelector<HTMLElement>(`[data-tab="${active}"]`);
    if (!strip || !tab) {
      return;
    }
    setBar({ left: tab.offsetLeft, width: tab.offsetWidth });
    strip.scrollTo?.({ left: tab.offsetLeft - (strip.clientWidth - tab.offsetWidth) / 2, behavior: "smooth" });
  }, [active, sections.length]);

  useMousetrap("escape", close);

  const swipe = React.useRef<{ x: number; y: number } | null>(null);
  const onTouchStart = (e: React.TouchEvent) => {
    const target = e.target as HTMLElement;
    // Not from a slider or a box that scrolls sideways itself.
    if (query !== "" || target.closest("input, textarea, [role=slider], .MuiSlider-root, [data-no-swipe]")) {
      swipe.current = null;
      return;
    }
    swipe.current = { x: e.touches[0].clientX, y: e.touches[0].clientY };
  };
  const onTouchEnd = (e: React.TouchEvent) => {
    const start = swipe.current;
    swipe.current = null;
    if (!start) {
      return;
    }
    const dx = e.changedTouches[0].clientX - start.x;
    const dy = e.changedTouches[0].clientY - start.y;
    if (Math.abs(dx) < SWIPE_PX || Math.abs(dx) < 1.5 * Math.abs(dy)) {
      return;
    }
    const i = sections.findIndex((s) => s.id === active);
    const next = sections[i + (dx < 0 ? 1 : -1)];
    if (next) {
      show(next.id);
    }
  };

  const actions = entries.filter(isSettingsAction);
  const searching = query !== "";

  return (
    <div className={clsx(styles.window, "phone-settings-window")}>
      <header className="phone-settings-head">
        {searchOpen ? (
          <label className={clsx(styles.search, "phone-settings-search")}>
            <SearchRoundedIcon />
            <input
              ref={searchInput}
              className={styles.searchInput}
              value={typed}
              autoFocus={true}
              placeholder={Messages.search()}
              aria-label={Messages.search()}
              spellCheck={false}
              onChange={(e) => setTyped(e.target.value)}
              data-testid="settings-search"
            />
            <button
              type="button"
              className={styles.searchClear}
              aria-label={Messages.close()}
              onClick={() => {
                setTyped("");
                setSearchOpen(false);
              }}
            >
              <ClearRoundedIcon />
            </button>
          </label>
        ) : (
          <>
            <h1 className="phone-settings-title">{PhoneMessages.settings()}</h1>
            <IconButton aria-label={Messages.search()} onClick={() => setSearchOpen(true)}>
              <SearchRoundedIcon />
            </IconButton>
          </>
        )}
        <IconButton aria-label={Messages.close()} onClick={close}>
          <CloseIcon />
        </IconButton>
      </header>
      <div className={clsx("phone-settings-tabs", searching && "phone-settings-tabs-dim")} ref={tabsRef} role="tablist">
        {sections.map((section) => {
          const none = found !== null && !found.has(section.id);
          return (
            <button
              key={section.id}
              type="button"
              role="tab"
              data-tab={section.id}
              aria-selected={section.id === active}
              disabled={none}
              className={clsx(
                "phone-settings-tab",
                section.id === active && !searching && "phone-settings-tab-on",
                none && styles.entryNone,
                addonsGlows && section.id === SETTINGS_SECTION.addons && hintStyles.glow,
              )}
              onClick={() => {
                setTyped("");
                setSearchOpen(false);
                show(section.id);
              }}
              data-testid={`settings-index-${section.id}`}
            >
              {section.icon}
              <span>{section.name()}</span>
            </button>
          );
        })}
        {actions.map((action) => (
          <button key={action.name()} type="button" className="phone-settings-tab" onClick={action.onClick}>
            {action.icon}
            <span>{action.name()}</span>
          </button>
        ))}
        {!searching && (
          <span className="phone-settings-bar" style={{ transform: `translateX(${bar.left}px)`, width: bar.width }} />
        )}
      </div>
      <div
        ref={pageRef}
        className={clsx(
          "phone-settings-main",
          direction === "left" ? "phone-settings-from-right" : "phone-settings-from-left",
        )}
        onTouchStart={onTouchStart}
        onTouchEnd={onTouchEnd}
        data-testid="settings-page"
      >
        {sections.map((section) => (
          <Section
            key={section.id}
            section={section}
            query={query}
            hidden={searching ? found !== null && !found.has(section.id) : section.id !== active}
          />
        ))}
        <BuildInfo className={styles.build} enableAdvancedUserClick={true} />
      </div>
    </div>
  );
});
