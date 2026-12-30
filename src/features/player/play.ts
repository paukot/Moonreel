// SPDX-License-Identifier: GPL-3.0-or-later
// The one action behind every Play control. The resume question is the page's: it is asked
// here, before there is a session, and the host never asks (docs/02, Resume prompt).
import type { QueryClient } from '@tanstack/react-query';
import type { PlayerCommand } from '../../api/bindings/PlayerCommand';
import type { QueueItem } from '../../api/bindings/QueueItem';
import type { StartAt } from '../../api/bindings/StartAt';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { backendsQuery, settingsQuery } from '../../app/queries';
import { showToast } from '../../components/ui/toasts';
import { useListStore } from '../library/listStore';
import { entryQuery } from '../library/queries';
import { catalogQuery } from '../show/show';
import { MOST_QUEUED } from './queue';
import { usePlayerStore, type Wish } from './store';

/**
 * `resume` and `beginning` are for controls that say which they mean, such as "Continue
 * Ep 7". `saved` leaves it to the setting and, when that says so, to the user.
 */
export type Intent = 'saved' | 'resume' | 'beginning';

/** What a play is asked to do beyond its episode. */
export type How = Pick<Wish, 'backend' | 'queue' | 'file_id'>;

/** A command that never got as far as a session: the bar has nothing to show it in. */
function report(error: unknown): void {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}

export const sendPlayer = (command: PlayerCommand) => commands.player_command(command).catch(report);

/** Plays the episodes one after the other, in the order they are given. */
export async function playInOrder(client: QueryClient, items: readonly QueueItem[]): Promise<void> {
  const [first, ...rest] = items;
  if (!first) return;
  const { file_id, ...wish } = first;
  if (!(await start(client, { ...wish, ...(file_id !== null && { file_id }) }, 'beginning'))) return;
  // What waited belongs to an order that is given up.
  await sendPlayer('queue_clear');
  await sendPlayer({ queue_last: rest.slice(0, MOST_QUEUED) });
}

/** True once there is a session. */
export async function start(client: QueryClient, wish: Wish, at: StartAt): Promise<boolean> {
  usePlayerStore.setState({ question: null });
  try {
    const settings = await client.query({ ...settingsQuery, staleTime: 'static' });
    const session = await commands.player_play({
      show: wish.show,
      title: wish.title,
      episode: wish.episode,
      mode: wish.mode,
      quality: settings['playback.quality'],
      start: at,
      backend: wish.backend ?? null,
      queue: wish.queue ?? [],
      ...(wish.file_id !== undefined ? { file_id: wish.file_id } : {}),
    });
    usePlayerStore.setState({ asked: { session, wish } });
    return true;
  } catch (error) {
    report(error);
    return false;
  }
}

/** The custom command cannot be told where to start, so there would be nothing to ask. */
async function canResume(client: QueryClient, wish: Wish): Promise<boolean> {
  if (wish.backend) return wish.backend !== 'custom';
  const backends = await client.query(backendsQuery);
  return backends.find((one) => one.used)?.backend !== 'custom';
}

/** Whether "Watch again?" comes first: a completed show, of which more than an episode may be wanted. */
async function isOver(client: QueryClient, { show }: Wish): Promise<boolean> {
  if (!('anilist' in show) || useListStore.getState().onlyLooked.has(show.anilist)) return false;
  try {
    return (await client.query({ ...entryQuery(show.anilist), staleTime: 0 })).entry?.status === 'completed';
  } catch {
    // It is no reason not to play.
    return false;
  }
}

export async function play(client: QueryClient, wish: Wish, intent: Intent): Promise<void> {
  if ('anilist' in wish.show && (await isOver(client, wish))) {
    const go = () => void begin(client, wish, intent);
    return useListStore.setState({ again: { show: wish.show.anilist, title: wish.title, go } });
  }
  await begin(client, wish, intent);
}

async function begin(client: QueryClient, wish: Wish, intent: Intent): Promise<void> {
  const at = intent === 'saved' ? await savedStart(client, wish) : intent;
  if (at) await start(client, wish, at);
}

/** Where the setting has it start. Nothing where the user is asked, or where that cannot be told. */
async function savedStart(client: QueryClient, wish: Wish): Promise<StartAt | undefined> {
  try {
    const policy = (await client.query({ ...settingsQuery, staleTime: 'static' }))['playback.resume'];
    if (policy !== 'ask') return policy === 'always' ? 'resume' : 'beginning';
    const shown = await client.query(catalogQuery(wish.show));
    const position = shown.episodes.find((saved) => saved.episode === wish.episode)?.resume_at;
    if (position === null || position === undefined || !(await canResume(client, wish))) return 'beginning';
    usePlayerStore.setState({ question: { ...wish, position } });
  } catch (error) {
    report(error);
  }
  return undefined;
}
