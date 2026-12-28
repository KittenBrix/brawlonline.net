// game_client_view.tsx - Settings > Game client, drawn (game_client_setting.tsx has the state): the clients with the unusable
// ones greyed and their reason, then each client's versions with "newest", "preview" and "offline only" marks, and adding one
// from a file. Nothing is downloaded before the player agreed to its size. The same view runs on iOS (one version) and Android (docs/mobile-backends.md, section 7). Rows are upstream's settings_kit, as the fork's others.
import MemoryOutlinedIcon from "@mui/icons-material/MemoryOutlined";
import type { EngineClient, EngineDownload, EngineOffer, EnginesState, EngineVersion } from "engines/ipc";
import React from "react";

import { ConfirmationModal } from "@/components/confirmation_modal/confirmation_modal";
import {
  SettingButton,
  SettingNote,
  SettingProgress,
  SettingRow,
  SettingSegmented,
  SettingValue,
} from "@/pages/settings/settings_kit";

import { GameClientMessages as Messages } from "./game_client.messages";

export type GameClientActions = {
  /** A client's newest version that can be used. */
  selectClient: (backend: string) => void;
  select: (backend: string, version: string) => void;
  /** Installs (if it is only offered) and plays an older version. */
  revert: (backend: string, version: string) => void;
  preview: (backend: string, version: string) => void;
  leavePreview: () => void;
  pin: (backend: string, version: string) => void;
  unpin: (backend: string, version: string) => void;
  /** Downloads a version. `replace`: also one that the player added. */
  install: (backend: string, version: string, replace: boolean) => void;
  /** Stops the download. */
  cancel: () => void;
  /** Adds a client from a zip or a folder, which the system's picker asks for. */
  sideload: (folder: boolean) => void;
};

/** What the player is asked before it is done. */
type Question = { title: string; body: string[]; confirm: string; run: () => void };

type Props = {
  state: EnginesState;
  actions: GameClientActions;
  /** A change is under way. */
  busy?: boolean;
  progress?: EngineDownload | null;
  /** What the last change has to tell. */
  notice?: string | null;
  /** Why the versions to download aren't known. */
  lookupError?: string | null;
  /** Why the last change was refused. */
  error?: string | null;
};

/** semver's order: 1.2.0-beta.1 comes before 1.2.0. */
export function compareVersions(a: string, b: string): number {
  const parts = (text: string) => {
    const [core, pre] = text.replace(/^v/, "").split(/-(.*)/s);
    return {
      numbers: core.split(".").map((n) => Number.parseInt(n, 10) || 0),
      pre: pre ?? null,
    };
  };
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.numbers.length, y.numbers.length); i += 1) {
    const diff = (x.numbers[i] ?? 0) - (y.numbers[i] ?? 0);
    if (diff !== 0) {
      return Math.sign(diff);
    }
  }
  if (x.pre === y.pre) {
    return 0;
  }
  if (x.pre === null) {
    return 1;
  }
  if (y.pre === null) {
    return -1;
  }
  return x.pre < y.pre ? -1 : 1;
}

type Entry = {
  version: string;
  preview: boolean;
  offlineOnly: boolean;
  installed?: EngineVersion;
  /** To download, also when another build of it is installed. */
  offer?: EngineOffer;
};

/** So many that aren't installed are shown before the player asks for the rest. */
const OFFERS_SHOWN = 3;

const entriesOf = (client: EngineClient, state: EnginesState): Entry[] => {
  const installed = state.versions.filter((v) => v.backend === client.id);
  const offered = state.offers.filter((o) => o.backend === client.id);
  const entries: Entry[] = [
    ...installed.map((v) => ({
      version: v.version,
      preview: v.preview,
      offlineOnly: v.offlineOnly,
      installed: v,
      offer: offered.find((o) => o.version === v.version),
    })),
    ...offered
      .filter((o) => !installed.some((v) => v.version === o.version))
      .map((o) => ({
        version: o.version,
        preview: o.preview,
        offlineOnly: o.offlineOnly,
        offer: o,
      })),
  ];
  return entries.sort((a, b) => compareVersions(b.version, a.version));
};

export const GameClientView = ({ state, actions, busy, progress, notice, error, lookupError }: Props) => {
  const [question, setQuestion] = React.useState<Question | null>(null);
  const [asking, setAsking] = React.useState(false);
  const ask = (next: Question) => {
    setQuestion(next);
    setAsking(true);
  };
  const locked = busy === true || progress != null || state.gameRunning || !state.ready;
  const lockedWhy = state.gameRunning ? Messages.cantChange() : !state.ready ? Messages.starting() : undefined;
  const current = state.clients.find((client) => client.selected) ?? null;
  const greyed = state.clients.filter((client) => !client.usable);
  const shown = state.clients.filter((client) => client.selected || (client.usable && !state.linked));
  const has = (client: EngineClient) => entriesOf(client, state).length > 0;
  const nameOf = (backend: string) => state.clients.find((client) => client.id === backend)?.name ?? backend;
  const askToAdd = (folder: boolean) =>
    ask({
      title: Messages.addTitle(),
      body: [Messages.addBody(), folder ? Messages.addFolderBody() : Messages.addFileBody()],
      confirm: Messages.choose(),
      run: () => actions.sideload(folder),
    });
  return (
    <>
      <SettingRow
        icon={<MemoryOutlinedIcon />}
        label={Messages.label()}
        description={Messages.description()}
        testId="game-client"
        tooltip={lockedWhy}
        disabled={locked}
        below={
          <>
            {greyed.map((client) => (
              <SettingNote key={client.id} testId={`game-client-${client.id}-reason`}>
                {client.name}: {Messages.unusable(client.reason ?? "")}
              </SettingNote>
            ))}
            {!state.linked &&
              state.ready &&
              shown
                .filter((client) => !has(client))
                .map((client) => (
                  <SettingNote key={client.id} testId={`game-client-${client.id}-nothing`}>
                    {Messages.nothingToInstall(client.name)}
                  </SettingNote>
                ))}
            {progress != null && (
              <DownloadProgress progress={progress} name={nameOf(progress.backend)} cancel={actions.cancel} />
            )}
            {lookupError != null && lookupError !== "" && (
              <SettingNote testId="game-client-lookup-error">{Messages.lookupFailed(lookupError)}</SettingNote>
            )}
            {notice != null && notice !== "" && <SettingNote testId="game-client-notice">{notice}</SettingNote>}
            {error != null && error !== "" && (
              <SettingNote error={true} testId="game-client-error">
                {Messages.failed(error)}
              </SettingNote>
            )}
          </>
        }
      >
        <SettingSegmented
          aria-label={Messages.clientsLabel()}
          value={current?.id ?? ""}
          disabled={locked || state.linked}
          onChange={actions.selectClient}
          options={state.clients.map((client) => ({
            value: client.id,
            label: client.name,
            // A client that can't be used here, or that has nothing installed to play.
            disabled: !client.usable || (client.installed === 0 && !client.selected),
            testId: `game-client-${client.id}`,
          }))}
        />
      </SettingRow>
      {shown.map((client) => (
        <Versions
          key={client.id}
          client={client}
          state={state}
          actions={actions}
          ask={ask}
          locked={locked}
          lockedWhy={lockedWhy}
        />
      ))}
      {!state.linked && (
        <SettingRow
          label={Messages.addLabel()}
          description={Messages.addDescription()}
          testId="game-client-add"
          tooltip={lockedWhy}
          disabled={locked}
        >
          <SettingButton disabled={locked} onClick={() => askToAdd(false)} data-testid="game-client-add-file">
            {Messages.fromFile()}
          </SettingButton>
          <SettingButton disabled={locked} onClick={() => askToAdd(true)} data-testid="game-client-add-folder">
            {Messages.fromFolder()}
          </SettingButton>
        </SettingRow>
      )}
      <ConfirmationModal
        open={asking}
        title={question?.title ?? ""}
        confirmText={question?.confirm}
        onClose={() => setAsking(false)}
        onSubmit={() => question?.run()}
      >
        {question?.body.map((text) => (
          <p key={text}>{text}</p>
        ))}
      </ConfirmationModal>
    </>
  );
};

const DownloadProgress = ({
  progress,
  name,
  cancel,
}: {
  progress: EngineDownload;
  name: string;
  cancel: () => void;
}) => {
  const { version, done, total } = progress;
  const downloading = progress.phase === "downloading";
  return (
    <SettingProgress
      testId="game-client-progress"
      text={downloading ? Messages.downloading(name, version, done, total) : Messages.installing(name, version)}
      percent={downloading && total > 0 ? Math.min(100, (100 * done) / total) : undefined}
      cancel={
        downloading && (
          <SettingButton onClick={cancel} data-testid="game-client-cancel">
            {Messages.cancel()}
          </SettingButton>
        )
      }
    />
  );
};

const Versions = ({
  client,
  state,
  actions,
  ask,
  locked,
  lockedWhy,
}: {
  client: EngineClient;
  state: EnginesState;
  actions: GameClientActions;
  ask: (question: Question) => void;
  locked: boolean;
  lockedWhy?: string;
}) => {
  const [all, setAll] = React.useState(false);
  const entries = entriesOf(client, state);
  const newest = entries.find((entry) => !entry.preview)?.version;
  const selected = entries.find((entry) => entry.installed?.selected);
  const more = entries.filter((entry) => !entry.installed).slice(OFFERS_SHOWN);
  const shown = all ? entries : entries.filter((entry) => !more.includes(entry));
  return (
    <>
      {shown.map((entry) => {
        const v = entry.installed;
        const marks = [
          v?.selected && Messages.inUse(),
          entry.version === newest && Messages.newest(),
          entry.preview && Messages.preview(),
          v?.noOnline ? Messages.noOnline() : entry.offlineOnly && Messages.offlineOnly(),
          v?.sideloaded && Messages.addedByYou(),
          v?.pinned && Messages.pinned(),
          !v && Messages.notDownloaded(),
          v && !v.sideloaded && entry.offer && Messages.newerBuild(),
        ].filter((mark): mark is string => typeof mark === "string");
        // (One without online play is no matter of its version.)
        const oldCore = entry.offlineOnly && !v?.noOnline;
        const older = selected !== undefined && compareVersions(entry.version, selected.version) < 0;
        return (
          <SettingRow
            key={entry.version}
            sub={true}
            label={Messages.version(client.name, entry.version)}
            description={
              <>
                {marks.join(" · ")}
                {oldCore && <span title={Messages.offlineOnlyHint()}> ⓘ</span>}
                {v && !v.usable && v.reason && <div>{Messages.unusable(v.reason)}</div>}
              </>
            }
            testId={`game-client-version-${client.id}-${entry.version}`}
            tooltip={lockedWhy}
            disabled={locked}
          >
            {state.linked ? (
              <SettingValue>{Messages.inUse()}</SettingValue>
            ) : (
              <Controls entry={entry} client={client} older={older} actions={actions} ask={ask} disabled={locked} />
            )}
          </SettingRow>
        );
      })}
      {!all && more.length > 0 && (
        <SettingButton kind="quiet" onClick={() => setAll(true)} data-testid={`game-client-${client.id}-older`}>
          {Messages.showOlder(more.length)}
        </SettingButton>
      )}
      {state.linked && <SettingNote testId="game-client-one-version">{Messages.oneVersion(client.name)}</SettingNote>}
    </>
  );
};

const Controls = ({
  entry,
  client,
  older,
  actions,
  ask,
  disabled,
}: {
  entry: Entry;
  client: EngineClient;
  older: boolean;
  actions: GameClientActions;
  ask: (question: Question) => void;
  disabled: boolean;
}) => {
  const { installed: v, offer, version } = entry;
  const backend = client.id;
  const button = (text: string, onClick: () => void, name: string, kind?: "main") => (
    <SettingButton kind={kind} disabled={disabled} onClick={onClick} data-testid={`game-client-${name}`}>
      {text}
    </SettingButton>
  );
  /** Does `run`, after the player agreed to the download when it needs one. */
  const agreed = (run: () => void, replace = false) => {
    if (!offer || (v && !replace)) {
      return run;
    }
    const body = [
      Messages.downloadBody(offer.bytes),
      ...(offer.offlineOnly ? [Messages.offlineOnlyHint()] : []),
      ...(v?.sideloaded ? [Messages.replaceBody()] : []),
    ];
    return () => ask({ title: Messages.downloadTitle(client.name, version), body, confirm: Messages.download(), run });
  };
  const install = () => actions.install(backend, version, v?.sideloaded === true);
  const otherBuild =
    v && offer && button(v.sideloaded ? Messages.takeReleased() : Messages.update(), agreed(install, true), "replace");
  if (v?.selected) {
    return (
      <>
        {otherBuild}
        {entry.preview && button(Messages.leavePreview(), actions.leavePreview, "leave-preview")}
        {v.pinned
          ? button(Messages.unpin(), () => actions.unpin(backend, version), "unpin")
          : button(Messages.pin(), () => actions.pin(backend, version), "pin")}
      </>
    );
  }
  let play;
  if (entry.preview) {
    play = button(
      Messages.tryPreview(),
      agreed(() => actions.preview(backend, version)),
      "preview",
    );
  } else if (older) {
    play = button(
      Messages.goBack(),
      agreed(() => actions.revert(backend, version)),
      "revert",
    );
  } else if (v) {
    play = button(Messages.use(), () => actions.select(backend, version), "use");
  } else {
    play = button(Messages.install(), agreed(install), "install", "main");
  }
  return (
    <>
      {otherBuild}
      {play}
    </>
  );
};
