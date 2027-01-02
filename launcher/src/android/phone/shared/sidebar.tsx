// sidebar.tsx - the sidebar in the phone apps (README.md beside this file): upstream's parts (its page buttons, set-up
// ring, play dialogs) in a column of the phone's own. The phone bundles use this module wherever the app imports
// @/app/shell/sidebar; this file's own import of it is upstream's.
//
// copy-of: renderer/app/shell/sidebar.tsx Sidebar bf3791ec
// copy-of: renderer/app/shell/sidebar.tsx ToolsMenu 9cf5ec6e
// copy-of: renderer/app/shell/sidebar.tsx LogoButton 541c2cd5
import { PRODUCT_NAME } from "@common/product";
import KeyboardDoubleArrowLeftRoundedIcon from "@mui/icons-material/KeyboardDoubleArrowLeftRounded";
import KeyboardDoubleArrowRightRoundedIcon from "@mui/icons-material/KeyboardDoubleArrowRightRounded";
import LoginRoundedIcon from "@mui/icons-material/LoginRounded";
import MenuRoundedIcon from "@mui/icons-material/MenuRounded";
import Button from "@mui/material/Button";
import ButtonBase from "@mui/material/ButtonBase";
import IconButton from "@mui/material/IconButton";
import Popover from "@mui/material/Popover";
import Tooltip from "@mui/material/Tooltip";
import useMediaQuery from "@mui/material/useMediaQuery";
import { clsx } from "clsx";
import log from "electron-log";
import React, { useMemo, useState } from "react";

import { HeaderMessages } from "@/app/header/header.messages";
import { UserMenu } from "@/app/header/user_menu/user_menu";
import logo from "@/app/shell/images/logo.png";
import { QueueBox } from "@/app/shell/queue_box";
import { ShellMessages as Messages } from "@/app/shell/shell.messages";
import type { NavItem } from "@/app/shell/sidebar";
import * as upstream from "@/app/shell/sidebar";
import styles from "@/app/shell/sidebar.module.css";
import { NotificationsBell } from "@/components/social/notifications_menu";
import { useDolphinActions } from "@/lib/dolphin/use_dolphin_actions";
import hintStyles from "@/lib/emissary/emissary_hint.module.css";
import { useEmissaryHintGlows } from "@/lib/emissary/use_emissary_hint";
import { useAccount } from "@/lib/hooks/use_account";
import { useLocalStorage } from "@/lib/hooks/use_local_storage";
import { useLoginModal } from "@/lib/hooks/use_login_modal";
import { usePhoneLayout } from "@/lib/hooks/use_phone_layout";
import { useSettingsModal } from "@/lib/hooks/use_settings_modal";
import { useShownVersion } from "@/lib/hooks/use_shown_version";
import { useToasts } from "@/lib/hooks/use_toasts";
import { openLatestIosRelease } from "@/lib/ios_release";
import { CalledSets } from "@/pages/tournaments/called_box";
import { useServices } from "@/services";

import { OldAppFirstRun } from "./old_app_import";
import { PhoneMessages } from "./phone.messages";

// Everything else the module exports, as it is (a module's own export wins over a star export).
// eslint-disable-next-line import/export
export * from "@/app/shell/sidebar";

const { AdminButton, NavLink, PlayDialogs, SetupStatus, TournamentsLink, useNavIndicator } = upstream;

/** (The old Android app cant make a Wii card, so it has no Wii page. The Tauri apps do.) */
// eslint-disable-next-line import/export -- this file's own wins over the star export's (as in skins_parts.tsx)
export const useShownPages: typeof upstream.useShownPages = (items) => {
  const pages = upstream.useShownPages(items);
  const tauri = window.launcher?.bootstrap?.isTauriMobile === true;
  return useMemo(() => (tauri ? pages : pages.filter((page) => page.subpath !== "wii")), [pages, tauri]);
};

/**
 * Open, or folded to its icons; remembered on this phone. `auto` (until the player picks) folds it held upright.
 */
type SidebarChoice = "auto" | "open" | "folded";
const SIDEBAR_KEY = "SIDEBAR";
const NARROW = "(max-width: 759px)";
/** Its width open: upstream's least (there is no edge to drag, which a finger scrolling beside it would catch). */
const OPEN_WIDTH = 216;
/** The app that the old Android app's players move to. */
const TAURI_ANDROID = window.launcher?.bootstrap?.isTauriMobile === true && window.launcher.bootstrap.isIos !== true;

const PhoneSidebar = ({ items }: { items: readonly NavItem[] }) => {
  const openLogin = useLoginModal((store) => store.openModal);
  const { open: openSettings } = useSettingsModal();
  const currentUser = useAccount((store) => store.user);
  const { showError } = useToasts();
  const [choice, setChoice] = useLocalStorage<SidebarChoice>(SIDEBAR_KEY, "auto");
  const narrow = useMediaQuery(NARROW);
  // The Android app held sideways: always open, without the fold button.
  const phone = usePhoneLayout();
  const shownVersion = useShownVersion();
  const sideways = !phone;
  const folded = !sideways && (choice === "folded" || (choice === "auto" && narrow));
  // Folded, the tools are a column: their names show beside them, not over the next one.
  const toolTip = folded ? "right" : undefined;
  const foldLabel = folded ? Messages.openSidebar() : Messages.foldSidebar();
  const { navRef, indicatorRef } = useNavIndicator(folded);
  // Tournaments only shows if the server lets this player see it
  const pages = useShownPages(items);

  return (
    <>
      <aside
        className={clsx(styles.side, folded && styles.folded, folded && "phone-sidebar")}
        style={folded ? undefined : { width: OPEN_WIDTH }}
        data-testid="sidebar"
        data-folded={folded ? "" : undefined}
      >
        <div className={styles.top}>
          <div className={styles.group}>
            <div className={styles.logoRow}>
              {/* The launcher's version under the logo, at its right (the window's corner holds the chat); on a phone,
                  the app's own release (use_shown_version.ts). */}
              <div className={styles.logoStack}>
                <LogoButton folded={folded} />
                <span className={styles.version} data-testid="sidebar-version">
                  {shownVersion}
                </span>
              </div>
            </div>
            <SetupStatus folded={folded} />
            <nav ref={navRef} className={styles.nav} data-indicator="">
              <span ref={indicatorRef} className={styles.indicator} aria-hidden="true" />
              {pages.map((item) => (
                <NavLink key={item.subpath} item={item} folded={folded} />
              ))}
              <TournamentsLink folded={folded} />
              <AdminButton folded={folded} />
            </nav>
          </div>
        </div>
        <div className={styles.spacer} />
        <div className={styles.group}>
          {/* The fold arrows: at the bottom, over the search and the player's card (Sarah's board). */}
          {!sideways && (
            <div className={styles.foldRow}>
              {/* A new tooltip on each fold: the button moves out from under the cursor, so the old one never heard the
                mouse leave and stayed on the screen with the new label (Sarah's board). */}
              <Tooltip
                key={folded ? "folded" : "open"}
                title={foldLabel}
                placement={folded ? "right" : "top"}
                disableInteractive={true}
              >
                <IconButton
                  size="small"
                  className={styles.foldButton}
                  aria-label={foldLabel}
                  aria-expanded={!folded}
                  data-testid={folded ? "sidebar-open" : "sidebar-fold"}
                  onClick={() => setChoice(folded ? "open" : "folded")}
                >
                  {folded ? (
                    <KeyboardDoubleArrowRightRoundedIcon fontSize="small" />
                  ) : (
                    <KeyboardDoubleArrowLeftRoundedIcon fontSize="small" />
                  )}
                </IconButton>
              </Tooltip>
            </div>
          )}
          <CalledSets folded={folded} />
          <QueueBox folded={folded} />
          {currentUser ? (
            <UserMenu user={currentUser} handleError={showError} variant={folded ? "folded" : "sidebar"} />
          ) : folded ? (
            <Tooltip title={HeaderMessages.logIn()} placement="right" disableInteractive={true}>
              <IconButton className={styles.logInIcon} aria-label={HeaderMessages.logIn()} onClick={openLogin}>
                <LoginRoundedIcon />
              </IconButton>
            </Tooltip>
          ) : (
            <Button className={styles.logIn} variant="contained" onClick={openLogin}>
              {HeaderMessages.logIn()}
            </Button>
          )}
          <div className={styles.tools}>
            <Tools placement={toolTip} openSettings={() => openSettings()} />
          </div>
        </div>
        <PlayDialogs />
        {TAURI_ANDROID && <OldAppFirstRun />}
      </aside>
    </>
  );
};

/** Upstream's tools, with the bell opening the notifications menu (its switch turns the sounds too). */
// eslint-disable-next-line import/export
export const Tools: typeof upstream.Tools = (props) => {
  // Called, not rendered: its list of tools, to change one.
  // eslint-disable-next-line new-cap
  const tools = (upstream.Tools(props) as React.ReactElement<{ children: React.ReactElement[] }>).props.children;
  return (
    <>
      {tools.map((tool) =>
        tool.key === "sounds" ? <NotificationsBell key="sounds" placement={props.placement} /> : tool,
      )}
    </>
  );
};

/**
 * The folded tools in a short window: a menu button whose popup rolls up over everything with the six in a column.
 * A pick closes it; the popup stays mounted so Report a bug's dialog (inside its button) stays open.
 */
// eslint-disable-next-line import/export
export const ToolsMenu = ({ openSettings }: { openSettings: () => void }) => {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const close = () => setAnchor(null);
  // Settings is inside: the menu button carries its glow (Tools).
  const settingsGlows = useEmissaryHintGlows();
  return (
    <div className={styles.tools}>
      <Tooltip title={anchor ? "" : Messages.toolsMenu()} placement="right" disableInteractive={true}>
        <IconButton
          aria-label={Messages.toolsMenu()}
          aria-haspopup="true"
          aria-expanded={anchor != null}
          data-testid="sidebar-tools-menu"
          className={settingsGlows && anchor == null ? hintStyles.glow : undefined}
          onClick={(event) => setAnchor(event.currentTarget)}
        >
          <MenuRoundedIcon />
        </IconButton>
      </Tooltip>
      <Popover
        open={anchor != null}
        anchorEl={anchor}
        onClose={close}
        keepMounted={true}
        // Centred on the button: MUI's default 16 px from the window's edge pushed it 6 px right of the column.
        marginThreshold={4}
        anchorOrigin={{ vertical: "top", horizontal: "center" }}
        transformOrigin={{ vertical: "bottom", horizontal: "center" }}
        slotProps={{ paper: { className: styles.toolsPopup } }}
      >
        <div className={styles.toolsColumn} onClick={close} data-testid="sidebar-tools-popup">
          <Tools placement="right" openSettings={openSettings} />
        </div>
      </Popover>
    </div>
  );
};

/**
 * The Tauri Android app updates itself (app/src/mobile/android/app_update.rs), not through upstream's updater, which is
 * idle there and answers "no update" whatever is out: the logo asks the app's own. With a newer release, the app shows
 * its own question over the page. Then, as upstream's, Project+'s files are looked at again.
 */
const AndroidLogoButton: typeof upstream.LogoButton = ({ folded }) => {
  const { dolphinService } = useServices();
  const { updateDolphin } = useDolphinActions(dolphinService);
  const { showInfo, showError } = useToasts();
  const [checking, setChecking] = useState(false);
  const check = async () => {
    setChecking(true);
    try {
      const { found, message } = await window.launcher.engines.checkAppUpdate();
      if (message != null) {
        showError(message);
      } else if (!found) {
        showInfo(HeaderMessages.noUpdateAvailable());
      }
      if (!found) {
        await updateDolphin();
      }
    } catch (err) {
      log.error(err);
      showError(HeaderMessages.failedToGetUpdates());
    } finally {
      setChecking(false);
    }
  };
  return (
    <LogoFace
      folded={folded}
      title={checking ? HeaderMessages.checkingForUpdates() : HeaderMessages.checkForUpdates()}
      busy={checking}
      onClick={() => void check()}
    />
  );
};

/** iOS updates through SideStore (or by hand): there the logo opens the newest iOS release's page. */
const IosLogoButton: typeof upstream.LogoButton = ({ folded }) => {
  const { showError } = useToasts();
  const [opening, setOpening] = useState(false);
  const open = () => {
    setOpening(true);
    openLatestIosRelease()
      .catch((err) => {
        log.error(err);
        showError(HeaderMessages.failedToGetUpdates());
      })
      .finally(() => setOpening(false));
  };
  return (
    <LogoFace
      folded={folded}
      title={opening ? PhoneMessages.openingLatestIosRelease() : PhoneMessages.openLatestIosRelease()}
      busy={opening}
      onClick={open}
    />
  );
};

/** Upstream's logo, for what a press does here. */
const LogoFace = ({
  folded,
  title,
  busy,
  onClick,
}: {
  folded: boolean;
  title: string;
  busy: boolean;
  onClick: () => void;
}) => (
  <Tooltip title={title} placement={folded ? "right" : "bottom"}>
    <ButtonBase
      className={clsx(styles.logo, folded && styles.logoIcon)}
      onClick={onClick}
      disabled={busy}
      aria-label={PRODUCT_NAME}
      data-testid="sidebar-logo"
    >
      {folded ? (
        <img src={logo} alt="" width={32} height={32} draggable={false} />
      ) : (
        <span className={styles.wordmark} aria-hidden="true">
          {PRODUCT_NAME}
        </span>
      )}
    </ButtonBase>
  </Tooltip>
);

const logoButton = (): typeof upstream.LogoButton => {
  const bootstrap = window.launcher?.bootstrap;
  if (bootstrap?.isIos === true) {
    return IosLogoButton;
  }
  return bootstrap?.isTauriMobile === true ? AndroidLogoButton : upstream.LogoButton;
};

// eslint-disable-next-line import/export
export const LogoButton = logoButton();

// eslint-disable-next-line import/export
export const Sidebar = window.launcher?.bootstrap?.isAndroid === true ? PhoneSidebar : upstream.Sidebar;
