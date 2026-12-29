// SPDX-License-Identifier: GPL-3.0-or-later
// The rows of the tools, as step 2 of the setup and the Tools page draw them (docs/02). The setup
// lists only what there is to do; the page lists every tool with where it is and what can be done
// about it.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { CircleAlert, TriangleAlert } from 'lucide-react';
import { useEffect, useId, useRef, type ReactNode } from 'react';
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
import { useToastOnceGone } from '../../components/toastOnceGone';
import { useFocusAfter } from '../../components/useHeldFocus';
import { playerName } from '../player/names';
import { toolsChanged } from './queries';
import {
  canChoose,
  commandWouldHelp,
  flatpakWouldHelp,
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
  // With it on, no other mpv is looked for, so a package of one would change nothing.
  const isFlatpakAskedFor = useSettings().data?.['players.mpv_flatpak'] === true;
  const flatpak = flatpakWouldHelp(status, hasPlayer, isFlatpakAskedFor);

  return (
    <div className="flex flex-col gap-4">
      {/* Above the rows: where nothing can be installed here, it is the way on. */}
      <Advice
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
  isWanted,
  flatpak,
  command,
}: {
  isWanted: boolean;
  flatpak: boolean;
  command: SetupStatus['command'];
}) {
  const { t } = useTranslation('setup');
  if (!isWanted && !flatpak) return null;
  return (
    <div className="flex flex-col gap-1">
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
  too_old: <TriangleAlert className="size-4 shrink-0 text-warning" />,
  missing: <CircleAlert className="size-4 shrink-0 text-warning" />,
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
  const standing = rowStanding(row, tools, hasPlayer);
  const customName = useSettings().data?.['players.custom_name'];
  const Heading = variant === 'setup' ? 'h2' : 'h3';
  const heading = useRef<HTMLHeadingElement>(null);
  // What it offered goes once it is done.
  const holding = useFocusAfter(() => heading.current);

  // Written out, so that the check of the strings finds them.
  const name = {
    player: () => t('tools.rows.player.name'),
    downloads: () => t('tools.rows.downloads.name'),
  }[row]();
  const help = {
    player: () => t('tools.rows.player.help'),
    downloads: () => t('tools.rows.downloads.help'),
  }[row]();
  const state = {
    ready: () => t('tools.state.ready'),
    too_old: () => t('tools.state.too_old'),
    missing: () => t('tools.state.missing'),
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

type Action = 'choose' | 'clear';

function run(tool: ToolStatus['id'], action: Action): Promise<unknown> {
  if (action === 'choose') return commands.setup_choose_path(tool);
  return commands.setup_clear_path(tool);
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
    onSettled: () => toolsChanged(client),
  });

  const isFound = tool.place === 'found';
  // The setup says nothing below a tool that is there, so its line says it, as a ready row does.
  const said =
    variant === 'setup' && isFound
      ? t('setup:tools.found', { names: [name, tool.version].filter(Boolean).join(' ') })
      : undefined;
  // What an action here was refused for is over once the tool is found.
  const { reset } = act;
  useEffect(() => {
    if (isFound) reset();
  }, [isFound, reset]);
  const error = act.error ? toIpcError(act.error) : null;
  // Named by what it does and which program it does it for.
  const button = (action: Action, label: string) => (
    <Button
      id={`${id}-${action}`}
      aria-labelledby={`${id}-${action} ${nameId}`}
      variant="ghost"
      loading={act.isPending && act.variables === action}
      onClick={() => act.mutate(action)}
    >
      {label}
    </Button>
  );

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
      </div>
      <Details tool={tool} variant={variant} />
      {error && (
        <p role="alert" className="flex items-start gap-2">
          <CircleAlert className="size-4 shrink-0 text-danger" />
          {errorText(error).body}
        </p>
      )}
      <div className="flex flex-wrap gap-2" {...holding}>
        {canChoose(tool.id) && button('choose', t('setup:tools.choose'))}
        {tool.user_path !== null && button('clear', t('setup:tools.forget'))}
      </div>
    </div>
  );
}

/** What is the matter with a tool. One that is there has nothing the matter with it. */
function State({ tool }: { tool: ToolStatus }) {
  const { t } = useTranslation('setup');
  if (tool.place === 'found') return null;
  const word = tool.place === 'too_old' ? t('tools.state.too_old') : t('tools.state.not_found');
  return <span className="text-caption text-text-secondary">{word}</span>;
}

const ORIGINS = {
  user: 'setup:tools.origin.user',
  system: 'setup:tools.origin.system',
  flatpak: 'setup:tools.origin.flatpak',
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

  return (
    <div className="flex flex-col gap-1 text-caption text-text-secondary">
      {tooOld && <p>{tooOld}</p>}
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
    </div>
  );
}
