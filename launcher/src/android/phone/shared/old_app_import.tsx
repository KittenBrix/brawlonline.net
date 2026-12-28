// old_app_import.tsx - brings data over from the old Android app (net.brawlonline.emissary) into the Tauri one: a row in
// Settings > Game, and the same window once by itself in a new profile. The `engines:oldApp*` channels (engines/api.ts,
// src-tauri/app/src/mobile/android/import_ipc.rs) do the work; how far a copy is, and its Cancel, are Android's own dialog.
import Checkbox from "@mui/material/Checkbox";
import FormControlLabel from "@mui/material/FormControlLabel";
import log from "electron-log";
import type { OldAppFolder, OldAppPart, OldAppResult, OldAppState } from "engines/ipc";
import React from "react";

import { ConfirmationModal } from "@/components/confirmation_modal/confirmation_modal";
import { useLocalStorage } from "@/lib/hooks/use_local_storage";
import { SettingButton, SettingNote, SettingRow } from "@/pages/settings/settings_kit";

import { OldAppMessages as Messages } from "./old_app.messages";

const FIRST_RUN_KEY = "OLD_APP_ASKED";
/** What the old app keeps in its launcher's own folder. */
const OF_LAUNCHER: OldAppPart[] = ["settings", "signIn", "skins", "stages", "music"];

const whyOf = (err: unknown) => {
  log.error(err);
  return err instanceof Error ? err.message : String(err);
};

/** The app's answer; null until it is there, and for one that failed. */
const useOldApp = () => {
  const [state, setState] = React.useState<OldAppState | null>(null);
  const look = React.useCallback(() => {
    window.launcher.engines.oldApp().then(setState).catch(log.error);
  }, []);
  React.useEffect(look, [look]);
  return { state, look };
};

const Parts = ({
  folder,
  chosen,
  disabled,
  onChange,
}: {
  folder: OldAppFolder;
  chosen: readonly OldAppPart[];
  disabled: boolean;
  onChange: (chosen: OldAppPart[]) => void;
}) => {
  const missing = OF_LAUNCHER.filter((id) => !folder.parts.some((part) => part.id === id));
  return (
    <>
      {folder.parts.map(({ id, count, bytes }) => (
        <div key={id}>
          <FormControlLabel
            control={
              <Checkbox
                checked={chosen.includes(id)}
                disabled={disabled}
                onChange={(e) => onChange(e.target.checked ? [...chosen, id] : chosen.filter((one) => one !== id))}
              />
            }
            label={`${Messages.name(id)} (${Messages.amount(id, count, bytes)})`}
          />
          {id === "disc" && (
            <SettingNote testId="old-app-disc-warning">{Messages.discWarning(bytes, folder.free)}</SettingNote>
          )}
        </div>
      ))}
      {missing.length > 0 && (
        <SettingNote testId="old-app-missing">
          {Messages.missing(missing)} {!folder.launcher && Messages.whyMissing()}
        </SettingNote>
      )}
    </>
  );
};

const Result = ({ result }: { result: OldAppResult }) => (
  <div data-testid="old-app-result">
    {result.parts.map(({ id, done, kept, failed, message }) => (
      <div key={id}>
        {Messages.result(id, done, kept, failed)}
        {message && <SettingNote error={true}>{message}</SettingNote>}
      </div>
    ))}
    {!result.ok && <SettingNote error={result.message != null}>{result.message ?? Messages.stopped()}</SettingNote>}
    {result.restart && <SettingNote testId="old-app-restart">{Messages.restart()}</SettingNote>}
  </div>
);

const OldAppDialog = ({ firstRun, onClose }: { firstRun?: boolean; onClose: () => void }) => {
  const [folder, setFolder] = React.useState<OldAppFolder | null>(null);
  const [chosen, setChosen] = React.useState<OldAppPart[]>([]);
  const [result, setResult] = React.useState<OldAppResult | null>(null);
  const [busy, setBusy] = React.useState<"picking" | "copying" | null>(null);
  const [error, setError] = React.useState<string | null>(null);

  const work = (kind: "picking" | "copying", run: () => Promise<void>) => {
    setBusy(kind);
    setError(null);
    run()
      .catch((err: unknown) => setError(Messages.failed(whyOf(err))))
      .finally(() => setBusy(null));
  };
  const pick = () =>
    work("picking", async () => {
      const found = await window.launcher.engines.oldAppPick();
      if (found.ok) {
        setFolder(found);
        setChosen(found.parts.map(({ id }) => id).filter((id) => id !== "disc"));
      } else {
        // (The app forgot the folder before, too.)
        setFolder(null);
        setError(found.message);
      }
    });
  const bring = () => work("copying", async () => setResult(await window.launcher.engines.oldAppRun(chosen)));

  if (result) {
    return (
      <ConfirmationModal
        open={true}
        title={Messages.doneTitle()}
        onClose={onClose}
        onSubmit={onClose}
        closeOnSubmit={false}
        confirmText={Messages.close()}
        cancelProps={{ sx: { display: "none" } }}
      >
        <Result result={result} />
      </ConfirmationModal>
    );
  }
  return (
    <ConfirmationModal
      open={true}
      title={Messages.title()}
      onClose={() => busy === null && onClose()}
      onSubmit={folder ? bring : pick}
      closeOnSubmit={false}
      confirmText={folder ? Messages.bring() : Messages.choose()}
      confirmProps={{ disabled: busy !== null || (folder !== null && chosen.length === 0) }}
      cancelText={firstRun ? Messages.later() : Messages.cancel()}
      cancelProps={{ disabled: busy !== null }}
    >
      {folder ? (
        <>
          <Parts folder={folder} chosen={chosen} disabled={busy !== null} onChange={setChosen} />
          <SettingButton disabled={busy !== null} onClick={pick}>
            {Messages.chooseAnother()}
          </SettingButton>
        </>
      ) : (
        <>
          {firstRun && <p>{Messages.firstRun()}</p>}
          <p>{Messages.how()}</p>
        </>
      )}
      <p>{busy === "copying" ? Messages.working() : Messages.untouched()}</p>
      {error && (
        <SettingNote error={true} testId="old-app-error">
          {error}
        </SettingNote>
      )}
    </ConfirmationModal>
  );
};

/** Settings > Game's row; none without the old app. */
export const OldAppSetting = () => {
  const { state, look } = useOldApp();
  const [open, setOpen] = React.useState(false);
  if (!state?.installed) {
    return null;
  }
  return (
    <>
      <SettingRow
        label={Messages.label()}
        description={Messages.description()}
        testId="old-app-setting"
        below={state.waiting && <SettingNote>{Messages.waiting()}</SettingNote>}
      >
        <SettingButton data-testid="old-app-start" onClick={() => setOpen(true)}>
          {Messages.start()}
        </SettingButton>
      </SettingRow>
      {open && (
        <OldAppDialog
          onClose={() => {
            setOpen(false);
            look();
          }}
        />
      )}
    </>
  );
};

/** The window by itself, once: the old app is on the phone and this one has nothing of the player's yet. */
export const OldAppFirstRun = () => {
  const [asked, setAsked] = useLocalStorage(FIRST_RUN_KEY, false);
  return asked ? null : <FirstRun onClose={() => setAsked(true)} />;
};

const FirstRun = ({ onClose }: { onClose: () => void }) => {
  const { state } = useOldApp();
  return state?.installed && state.fresh && !state.waiting ? <OldAppDialog firstRun={true} onClose={onClose} /> : null;
};
