// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import i18next from 'i18next';
import { useEffect, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation } from 'react-router';
import type { AppUpdate } from '../api/bindings/AppUpdate';
import type { CommandError } from '../api/bindings/CommandError';
import type { ProjectMessage } from '../api/bindings/ProjectMessage';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { Banner } from '../components/ui/Banner';
import { Button } from '../components/ui/Button';
import { useFocusAfter } from '../components/useHeldFocus';
import { HealthBanner } from '../features/engine/HealthBanner';
import { enginePacksQuery } from '../features/engine/queries';
import { advice, type Advice } from '../features/engine/state';
import { useBannerStore } from '../features/engine/store';
import { LOOK_AGAIN_MS } from '../features/time';
import { ABOUT_PAGE, isPutAway, stageOf, topicOf } from '../features/updates/state';
import { UpdateBanner } from '../features/updates/UpdateBanner';
import { offline, useConnectionStore } from './connection';
import { errorText } from './errorText';
import { useBootstrap } from './queries';

// The queries whose command runs the engine, and so asks the source.
const ASKS_SOURCE = ['engine_search', 'engine_episodes'];

/**
 * At most one banner. docs/02 (App shell) ranks them, and data that cannot be used comes
 * first: a newer Moonreel wrote it, or it cannot be read at all. Being offline comes last.
 */
export function BannerSlot() {
  // Redraws the text when the language changes.
  useTranslation(['errors', 'notices']);
  // A banner's buttons go with it, however it went, and the focus one had goes to the heading.
  const holding = useFocusAfter(() => document.querySelector<HTMLElement>('h1'));
  return (
    <div {...holding} className="pointer-events-auto empty:hidden">
      {useBanner()}
    </div>
  );
}

function useBanner(): ReactNode {
  const bootstrap = useBootstrap();
  const error = bootstrap.data?.storage_error ?? (bootstrap.error && toIpcError(bootstrap.error));
  const message = useMessage(bootstrap.data?.messages ?? []);
  const health = useHealth(Boolean(bootstrap.data?.banner));
  const update = useAppUpdate(bootstrap.data?.app_update);
  const isOffline = useConnectionStore((state) => offline(state) && !state.dismissed);

  if (error) return <Unusable error={error} />;
  // What the project knows is the better advice: the source can be down for everyone.
  if (message?.level === 'warning') return <Message message={message} />;
  if (health) return <HealthBanner advice={health} />;
  if (message) return <Message message={message} />;
  if (update) return <UpdateBanner update={update} />;
  return isOffline ? <Offline /> : null;
}

/** The first message that was not put away, and a warning before the others. */
function useMessage(messages: ProjectMessage[]) {
  const putAway = useBannerStore((store) => store.messages);
  const left = messages.filter((message) => !putAway.includes(message.id) && !isOver(message));
  useRedrawAt(Math.min(...left.map(({ until }) => (until === null ? Infinity : until * 1000))));
  return left.find((message) => message.level === 'warning') ?? left[0];
}

/** The host leaves out what is over, but the page can stay open for days. */
const isOver = ({ until }: ProjectMessage) => until !== null && until * 1000 <= Date.now();

/** With a pin too, which only changes what the button is called. */
const hasUpdate = (kind: Advice['kind']) => kind === 'update' || kind === 'unpin';

/** Draws the component again at this time, in milliseconds. */
function useRedrawAt(time: number) {
  const [, setRedraws] = useState(0);
  useEffect(() => {
    if (time === Infinity) return undefined;
    let timer: ReturnType<typeof setTimeout>;
    const wait = () => {
      const left = time - Date.now();
      if (left > 0) timer = setTimeout(wait, Math.min(left, LOOK_AGAIN_MS));
      else setRedraws((redraws) => redraws + 1);
    };
    wait();
    return () => clearTimeout(timer);
  }, [time]);
}

/** What to do about the engine, while there is a reason to and it was not put away. */
function useHealth(due: boolean) {
  const packs = useQuery({ ...enginePacksQuery, enabled: due });
  const putAway = useBannerStore((store) => store.health);
  if (!due || !packs.data) return undefined;
  const now = advice(packs.data);
  // One that was put away comes back when there is an update at last.
  return putAway && (!hasUpdate(now.kind) || hasUpdate(putAway)) ? undefined : now;
}

/** A newer Moonreel, unless it was put away or skipped. The About page tells of it itself. */
function useAppUpdate(update: AppUpdate | null | undefined) {
  const putAway = useBannerStore((store) => store.update);
  const { pathname } = useLocation();
  if (!update || pathname === ABOUT_PAGE || isPutAway(putAway, topicOf(update))) return undefined;
  const stage = stageOf(update);
  return stage === 'none' || (stage === 'offer' && update.offer?.skipped) ? undefined : update;
}

function Unusable({ error }: { error: CommandError }) {
  const { body, code } = errorText(error);
  return (
    <Banner level="blocking">
      {body} {code && <span className="text-caption text-text-muted">{code}</span>}
    </Banner>
  );
}

/** Written by the project, and drawn as text only: no markup, no links (docs/12). */
function Message({ message: { id, level, text } }: { message: ProjectMessage }) {
  const language = [i18next.language, i18next.language.split('-')[0] ?? '', 'en'].find((tag) => text[tag]) ?? 'en';
  return (
    <Banner level={level} onDismiss={() => useBannerStore.setState((store) => ({ messages: [...store.messages, id] }))}>
      <span lang={language}>{text[language]}</span>
    </Banner>
  );
}

function Offline() {
  const { t } = useTranslation();
  const client = useQueryClient();
  // All on screen may be answered from this computer, so AniList is asked for itself. What it
  // finds ends the banner, and then what is on screen is asked for again, but for what would
  // ask the source: a search and an episode list have a Retry of their own.
  const check = useMutation({
    mutationFn: () => commands.catalog_check_connection(),
    onSuccess: () =>
      client.refetchQueries({
        type: 'active',
        predicate: ({ queryKey }) => !ASKS_SOURCE.includes(String(queryKey[0])),
      }),
  });

  return (
    <Banner
      level="warning"
      action={
        <Button loading={check.isPending} onClick={() => check.mutate()}>
          {t('retry')}
        </Button>
      }
      onDismiss={() => useConnectionStore.setState({ dismissed: true })}
    >
      {t('offline')}
    </Banner>
  );
}
