// SPDX-License-Identifier: GPL-3.0-or-later
// The rows of the tools, as step 2 of the setup and the Tools page draw them (docs/02). The setup
// lists only what there is to do; the page lists every tool with where it is and what can be done
// about it.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { CircleAlert, CircleDashed, CircleX, TriangleAlert } from 'lucide-react';
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { SetupStatus } from '../../api/bindings/SetupStatus';
import type { ToolOrigin } from '../../api/bindings/ToolOrigin';
import type { ToolStatus } from '../../api/bindings/ToolStatus';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useSettings } from '../../app/queries';
import { InstallCommand } from '../../components/InstallCommand';
import { SettingGroup } from '../../components/SettingGroup';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { ProgressBar } from '../../components/ui/ProgressBar';
import { Spinner } from '../../components/ui/Spinner';
import { useToastOnceGone } from '../../components/toastOnceGone';
import { useFocusAfter } from '../../components/useHeldFocus';
import { playerName } from '../player/names';
import { byteSize } from '../units';
import { toolsChanged } from './queries';
import { useHelperOff } from './useHelperOff';
import {
  canChoose,
  commandWouldHelp,
  flatpakWouldHelp,
  isManaged,
  isSwitchedOff,
  rowStanding,
  TOOL_NAMES,
  TOOL_ROWS,
  toolsOf,
  type RowId,
  type RowStanding,
} from './tools';

/** The one command for a system whose package manager is not the way in. */
const FLATPAK_MPV = 'flatpak install flathub io.mpv.Mpv';

export type Variant = 'setup' | 'page';

export function ToolCards({
  status,
  hasPlayer,
  usesCustom,
  variant,
  more,
}: {
  status: SetupStatus;
  /** Whether an ordinary play would find a player. */
  hasPlayer: boolean;
  /** That player is the command the user has set. */
  usesCustom: boolean;
  variant: Variant;
  /** What a row has beside its tools. */
  more?: (row: RowId, tools: ToolStatus[]) => ReactNode;
}) {
  const { tools, command } = status;
  const shellMissing = toolsOf(tools, 'shell').some((tool) => tool.place !== 'found');
  // With it on, no other mpv is looked for, so a package of one would change nothing.
  const isFlatpakAskedFor = useSettings().data?.['players.mpv_flatpak'] === true;
  const flatpak = flatpakWouldHelp(status, hasPlayer, isFlatpakAskedFor);

  return (
    <div className="flex flex-col gap-4">
      {/* Above the rows: where nothing can be installed here, it is the way on. */}
      <Advice
        isShellMissing={shellMissing}
        isWanted={commandWouldHelp(tools, hasPlayer || flatpak || isFlatpakAskedFor)}
        flatpak={flatpak}
        command={command}
      />
      <SettingGroup>
        {TOOL_ROWS.map(({ id }) => (
          <li key={id}>
            <Card
              row={id}
              tools={toolsOf(tools, id)}
              hasPlayer={hasPlayer}
              usesCustom={id === 'player' && usesCustom}
              variant={variant}
              more={more}
            />
          </li>
        ))}
      </SettingGroup>
    </div>
  );
}

/** What can be done outside Moonreel about what is missing. */
function Advice({
  isShellMissing,
  isWanted,
  flatpak,
  command,
}: {
  isShellMissing: boolean;
  isWanted: boolean;
  flatpak: boolean;
  command: SetupStatus['command'];
}) {
  const { t } = useTranslation('setup');
  if (!isShellMissing && !isWanted && !flatpak) return null;
  return (
    <div className="flex flex-col gap-1">
      {isShellMissing && <p className="text-text-secondary">{t('tools.advice.shell')}</p>}
      {flatpak && <InstallCommand command={FLATPAK_MPV} />}
      {isWanted &&
        (command ? (
          <InstallCommand command={command.command} family={command.family} />
        ) : (
          !flatpak && <p className="text-text-secondary">{t('tools.advice.software_tool')}</p>
        ))}
    </div>
  );
}

/** A row that is ready, which is the usual case, has no badge. */
const ICONS: Record<Exclude<RowStanding, 'ready'>, ReactNode> = {
  installing: <Spinner />,
  failed: <CircleX className="size-4 shrink-0 text-danger" />,
  too_old: <TriangleAlert className="size-4 shrink-0 text-warning" />,
  missing: <CircleAlert className="size-4 shrink-0 text-warning" />,
  optional: <CircleDashed className="size-4 shrink-0 text-text-secondary" />,
  off: <CircleDashed className="size-4 shrink-0 text-text-secondary" />,
};

function Card({
  row,
  tools,
  hasPlayer,
  usesCustom,
  variant,
  more,
}: {
  row: RowId;
  tools: ToolStatus[];
  hasPlayer: boolean;
  usesCustom: boolean;
  variant: Variant;
  more?: (row: RowId, tools: ToolStatus[]) => ReactNode;
}) {
  const { t, i18n } = useTranslation('setup');
  const standing = rowStanding(row, tools, hasPlayer, useHelperOff());
  const customName = useSettings().data?.['players.custom_name'];
  const Heading = variant === 'setup' ? 'h2' : 'h3';
  const heading = useRef<HTMLHeadingElement>(null);
  // What it offered goes once it is done.
  const holding = useFocusAfter(() => heading.current);

  // Written out, so that the check of the strings finds them.
  const name = {
    shell: () => t('tools.rows.shell.name'),
    player: () => t('tools.rows.player.name'),
    downloads: () => t('tools.rows.downloads.name'),
    protection: () => t('tools.rows.protection.name'),
  }[row]();
  const help = {
    shell: () => t('tools.rows.shell.help'),
    player: () => t('tools.rows.player.help'),
    downloads: () => t('tools.rows.downloads.help'),
    protection: () => t('tools.rows.protection.help'),
  }[row]();
  const state = {
    ready: () => t('tools.state.ready'),
    installing: () => t('tools.state.installing'),
    failed: () => t('tools.state.failed'),
    too_old: () => t('tools.state.too_old'),
    missing: () => t('tools.state.missing'),
    optional: () => t('tools.state.optional'),
    off: () => t('tools.state.off'),
  }[standing]();

  const isSummary = variant === 'setup' && standing === 'ready';
  const found = tools
    .filter((tool) => tool.place === 'found')
    .map((tool) => [TOOL_NAMES[tool.id], tool.version].filter(Boolean).join(' '));

  return (
    <div className="flex flex-col gap-3 p-4 wrap-anywhere">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Heading ref={heading} id={`tool-${row}`} tabIndex={-1} className="rounded-sm text-label">
          {name}
        </Heading>
        {standing !== 'ready' && <Badge icon={ICONS[standing]}>{state}</Badge>}
      </div>
      {/* Says what has become of the row, which the eye sees at the badge. */}
      <p role="status" className="sr-only">
        {t('tools.said', { name, state })}
      </p>
      <p className="text-text-secondary">{help}</p>
      <div className="flex flex-col gap-4" {...holding}>
        {/* It has no row of its own among the tools. */}
        {usesCustom && <p>{t('tools.custom_used', { name: playerName('custom', customName) })}</p>}
        {!isSummary
          ? tools.map((tool) => <Entry key={tool.id} tool={tool} variant={variant} />)
          : found.length > 0 && <p>{t('tools.found', { names: new Intl.ListFormat(i18n.language).format(found) })}</p>}
        {more?.(row, tools)}
      </div>
    </div>
  );
}

type Action = 'install' | 'cancel' | 'choose' | 'clear' | 'remove';

function run(tool: ToolStatus['id'], action: Action): Promise<unknown> {
  if (action === 'choose') return commands.setup_choose_path(tool);
  if (action === 'clear') return commands.setup_clear_path(tool);
  // Only a tool that Moonreel installs offers these.
  if (!isManaged(tool)) return Promise.resolve();
  return { install: commands.setup_install, cancel: commands.setup_cancel, remove: commands.setup_remove }[action](
    tool,
  );
}

function Entry({ tool, variant }: { tool: ToolStatus; variant: Variant }) {
  const { t } = useTranslation(['setup', 'common', 'errors']);
  const client = useQueryClient();
  const tellOnceGone = useToastOnceGone();
  const id = useId();
  const nameId = `${id}-name`;
  const name = TOOL_NAMES[tool.id];
  const title = useRef<HTMLParagraphElement>(null);
  const holding = useFocusAfter(() => title.current);
  const act = useMutation({
    mutationFn: (action: Action) => run(tool.id, action),
    onError: tellOnceGone,
    // What an installation changes, its events tell.
    onSettled: (_answer, _error, action) => {
      if (action === 'choose' || action === 'clear' || action === 'remove') toolsChanged(client);
    },
  });

  const { installing, download, managed, place } = tool;
  const isFound = place === 'found';
  // The setup says nothing below a tool that is there, so its line says it, as a ready row does.
  const said =
    variant === 'setup' && isFound && !installing
      ? t('setup:tools.found', { names: [name, tool.version].filter(Boolean).join(' ') })
      : undefined;
  const helperOff = useHelperOff();
  // With the helper switched off, what an installation brought would not be used either.
  const canInstall = download && !isFound && !(helperOff && tool.id === 'curl_impersonate');
  // What an action here was refused for is over once something newer has happened to the tool: an
  // installation that starts or fails, or the tool being found.
  const { reset } = act;
  const isInstalling = installing !== null;
  const hasFailed = tool.failed !== null;
  useEffect(() => {
    if (isInstalling) reset();
  }, [isInstalling, reset]);
  useEffect(() => {
    if (hasFailed) reset();
  }, [hasFailed, reset]);
  useEffect(() => {
    if (isFound) reset();
  }, [isFound, reset]);
  // Moonreel's copy lies unused beside the one in use: a newer one of it would lie there too.
  const isOutdated = tool.update && tool.origin === 'managed';
  // One that is moot, once the tool is there, is not told any more.
  const failed = installing || (isFound && !isOutdated) ? null : tool.failed;
  const error = act.error ? toIpcError(act.error) : failed;
  // The button follows the error that is shown. Only an installation is tried again: a file is
  // chosen again, and a removal is left to the host.
  const isRetry = act.isError ? act.variables === 'install' : failed !== null;
  const canUpdate = variant === 'page' && isFound && isOutdated && download;
  const isAsked = (action: Action) => act.isPending && act.variables === action;
  // Named by what it does and which program it does it for.
  const button = (action: Action, label: string, primary?: boolean) => (
    <Button
      id={`${id}-${action}`}
      aria-labelledby={`${id}-${action} ${nameId}`}
      variant={primary ? 'secondary' : 'ghost'}
      loading={isAsked(action)}
      onClick={() => act.mutate(action)}
    >
      {label}
    </Button>
  );

  const size = download ? byteSize(download.size) : '';
  const install = isRetry
    ? t('common:retry')
    : place === 'too_old'
      ? t('setup:tools.install_newer', { size })
      : t('setup:tools.install', { size });

  return (
    <div className="flex flex-col gap-1">
      <div className="flex flex-wrap items-baseline gap-x-3">
        <p ref={title} id={said ? undefined : nameId} tabIndex={-1} className={cn('rounded-sm', !said && 'text-label')}>
          {said ?? name}
        </p>
        {/* The buttons are named by the program alone. */}
        {said && (
          <span id={nameId} hidden>
            {name}
          </span>
        )}
        <State tool={tool} />
        {canUpdate && <span className="text-caption text-accent">{t('setup:tools.update_available')}</span>}
      </div>
      <Details tool={tool} variant={variant} />
      {error && (
        <p role="alert" className="flex items-start gap-2">
          <CircleAlert className="size-4 shrink-0 text-danger" />
          {errorText(error).body}
        </p>
      )}
      {installing && <Progress name={name} progress={installing} />}
      <div className="flex flex-wrap gap-2" {...holding}>
        {installing ? (
          button('cancel', t('common:cancel'), true)
        ) : (
          <>
            {canInstall && button('install', install, true)}
            {canUpdate && button('install', t('setup:tools.update', { version: download.version, size }), true)}
            {canChoose(tool.id) && button('choose', t('setup:tools.choose'))}
            {tool.user_path !== null && button('clear', t('setup:tools.forget'))}
            {variant === 'page' && managed && (
              <Remove name={name} nameId={nameId} busy={isAsked('remove')} onConfirm={() => act.mutate('remove')} />
            )}
          </>
        )}
      </div>
    </div>
  );
}

/** What is the matter with a tool. One that is there has nothing the matter with it. */
function State({ tool }: { tool: ToolStatus }) {
  const { t } = useTranslation('setup');
  const helperOff = useHelperOff();
  if (!tool.installing && tool.place === 'found') return null;
  const word = tool.installing
    ? t('tools.state.installing')
    : isSwitchedOff(tool, helperOff)
      ? t('tools.state.off')
      : tool.place === 'too_old'
        ? t('tools.state.too_old')
        : t('tools.state.not_found');
  return <span className="text-caption text-text-secondary">{word}</span>;
}

const ORIGINS = {
  user: 'setup:tools.origin.user',
  system: 'setup:tools.origin.system',
  flatpak: 'setup:tools.origin.flatpak',
  managed: 'setup:tools.origin.managed',
  bundled: 'setup:tools.origin.bundled',
} as const satisfies Record<ToolOrigin, string>;

/** Where it is from, and what of it is not used. */
function Details({ tool, variant }: { tool: ToolStatus; variant: Variant }) {
  const { t } = useTranslation(['setup', 'errors']);
  const { id, version, path, origin, place, minimum } = tool;
  const tooOld =
    place === 'too_old' &&
    errorText({
      code: 'setup.version_too_old',
      params: { tool: TOOL_NAMES[id], found: version ?? '', needed: minimum ?? '' },
    }).body;
  // A tool that Moonreel would install and whose list has none for this system.
  const notListed = place !== 'found' && tool.no_download === 'not_listed';

  return (
    <div className="flex flex-col gap-1 text-caption text-text-secondary">
      {tooOld && <p>{tooOld}</p>}
      {notListed && <p>{errorText({ code: 'setup.unsupported_platform', params: { tool: TOOL_NAMES[id] } }).body}</p>}
      {variant === 'page' && path !== null && (
        <>
          <p className="flex flex-wrap gap-x-3">
            {version !== null && <span>{t('setup:tools.version', { version })}</span>}
            {origin && <span>{t(ORIGINS[origin])}</span>}
          </p>
          <p className="select-all">{path}</p>
        </>
      )}
      {tool.user_path !== null && origin !== 'user' && (
        <p>{t('setup:tools.chosen_unused', { path: tool.user_path })}</p>
      )}
      {variant === 'page' && tool.managed && origin !== 'managed' && (
        <p>{t('setup:tools.own_unused', { version: tool.managed.version })}</p>
      )}
    </div>
  );
}

function Progress({ name, progress }: { name: string; progress: NonNullable<ToolStatus['installing']> }) {
  const { t } = useTranslation('setup');
  const { phase, received, total } = progress;
  const word =
    phase === 'downloading'
      ? t('tools.phase.downloading', { received: byteSize(received), total: byteSize(total) })
      : phase === 'unpacking'
        ? t('tools.phase.unpacking')
        : phase === 'testing'
          ? t('tools.phase.testing')
          : t('tools.phase.preparing');
  return (
    <div className="flex flex-col gap-1">
      <ProgressBar value={total ? received / total : 0} label={t('tools.installing', { name })} />
      <p className="text-caption text-text-secondary">{word}</p>
    </div>
  );
}

function Remove({
  name,
  nameId,
  busy,
  onConfirm,
}: {
  name: string;
  nameId: string;
  busy: boolean;
  onConfirm: () => void;
}) {
  const { t } = useTranslation(['setup', 'common']);
  const id = useId();
  const [open, setOpen] = useState(false);
  return (
    <Dialog
      open={open}
      onOpenChange={setOpen}
      trigger={
        <Button id={id} aria-labelledby={`${id} ${nameId}`} variant="ghost" loading={busy}>
          {t('setup:tools.remove.open')}
        </Button>
      }
      title={t('setup:tools.remove.title', { name })}
      actions={
        <>
          <DialogClose render={<Button variant="ghost">{t('common:cancel')}</Button>} />
          <Button
            variant="danger"
            onClick={() => {
              setOpen(false);
              onConfirm();
            }}
          >
            {t('setup:tools.remove.confirm')}
          </Button>
        </>
      }
    >
      <p>{t('setup:tools.remove.body')}</p>
    </Dialog>
  );
}
