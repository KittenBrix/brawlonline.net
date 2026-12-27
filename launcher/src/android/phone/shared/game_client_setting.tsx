// game_client_setting.tsx - Settings > Game client in the Tauri mobile apps: the state and the changes, through the
// `engines:*` channels (engines/api.ts), for game_client_view.tsx. The old Android app has none of it (its Dolphin is the game).
import log from "electron-log";
import type { EngineDownload, EnginesOutcome, EnginesState } from "engines/ipc";
import React from "react";

import type { GameClientActions } from "./game_client_view";
import { GameClientView } from "./game_client_view";

/** How often a download's progress is asked for. */
const LOOK_MS = 500;

const whyOf = (err: unknown) => {
  log.error(err);
  return err instanceof Error ? err.message : String(err);
};

export const GameClientSetting = () => {
  const [state, setState] = React.useState<EnginesState | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const [notice, setNotice] = React.useState<string | null>(null);
  const [lookupError, setLookupError] = React.useState<string | null>(null);
  const [progress, setProgress] = React.useState<EngineDownload | null>(null);
  /** Counts the changes: an answer from before the last one is out of date. */
  const changes = React.useRef(0);

  React.useEffect(() => {
    let current = true;
    const start = async () => {
      const { engines } = window.launcher;
      const before = changes.current;
      const now = await engines.list();
      if (current && changes.current === before) {
        setState(now);
      }
      if (now.linked) {
        return;
      }
      // One that was started before the page was left goes on.
      const download = await engines.progress();
      if (current && changes.current === before) {
        setProgress(download);
      }
      const looked = await engines.refresh();
      if (current) {
        setLookupError(looked.ok ? null : looked.message);
        if (changes.current === before) {
          setState(looked.state);
        }
      }
    };
    start().catch(log.error);
    return () => {
      current = false;
    };
  }, []);

  const watching = busy || progress !== null;
  React.useEffect(() => {
    if (!watching) {
      return undefined;
    }
    let current = true;
    const timer = window.setInterval(() => {
      const look = async () => {
        const now = await window.launcher.engines.progress();
        if (!current) {
          return;
        }
        setProgress(now);
        // The end of one that another visit of the page started.
        if (now === null && !busy) {
          setState(await window.launcher.engines.list());
        }
      };
      look().catch(log.error);
    }, LOOK_MS);
    return () => {
      current = false;
      window.clearInterval(timer);
    };
  }, [watching, busy]);

  const actions = React.useMemo<GameClientActions>(() => {
    const { engines } = window.launcher;
    const change = (run: () => Promise<EnginesOutcome>) => {
      changes.current += 1;
      setBusy(true);
      setError(null);
      setNotice(null);
      run()
        .then((outcome) => {
          setState(outcome.state);
          setError(outcome.ok ? null : outcome.message);
          setNotice(outcome.ok ? outcome.message : null);
        })
        .catch((err: unknown) => setError(whyOf(err)))
        .finally(() => {
          setBusy(false);
          setProgress(null);
        });
    };
    return {
      selectClient: (backend) => change(() => engines.select({ backend })),
      select: (backend, version) => change(() => engines.select({ backend, version })),
      revert: (backend, version) => change(() => engines.revert({ backend, version })),
      preview: (backend, version) => change(() => engines.preview({ backend, version })),
      leavePreview: () => change(() => engines.leavePreview()),
      pin: (backend, version) => change(() => engines.pin({ backend, version })),
      unpin: (backend, version) => change(() => engines.unpin({ backend, version })),
      install: (backend, version, replace) => change(() => engines.install({ backend, version, replace })),
      cancel: () => void engines.cancel().catch(log.error),
      sideload: (folder) => change(() => engines.sideload(folder)),
    };
  }, []);

  return state === null ? null : (
    <GameClientView
      state={state}
      actions={actions}
      busy={busy}
      progress={progress}
      notice={notice}
      error={error}
      lookupError={lookupError}
    />
  );
};
