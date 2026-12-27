// SPDX-License-Identifier: GPL-3.0-or-later
// The way of the newest ani-cli, from the click to the result (docs/12, The escape hatch). It is
// kept here and not in the dialog, because the test goes on when the dialog is closed.
import type { QueryClient } from '@tanstack/react-query';
import i18next from 'i18next';
import { create } from 'zustand';
import type { CommandError } from '../../api/bindings/CommandError';
import type { UntestedResult } from '../../api/bindings/UntestedResult';
import type { UntestedScript } from '../../api/bindings/UntestedScript';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { engineStatusQuery } from '../../app/queries';
import { showToast } from '../../components/ui/toasts';
import { enginePacksQuery, toastError } from './queries';

export interface Script {
  version: string;
  sha256: string;
}

export type Phase =
  | { at: 'explain' }
  | { at: 'fetching' }
  | { at: 'found'; found: UntestedScript }
  | { at: 'testing'; script: Script }
  | { at: 'installing'; found: UntestedScript }
  | { at: 'done'; script: Script; result: UntestedResult }
  | { at: 'failed'; error: CommandError };

export const useUntested = create<{ open: boolean; used: boolean; phase: Phase }>(() => ({
  open: false,
  /** Opened at least once in this run. */
  used: false,
  phase: { at: 'explain' },
}));

const isRunning = ({ at }: Phase) => at === 'testing' || at === 'installing';
const enter = <P extends Phase>(phase: P): P => {
  useUntested.setState({ phase });
  return phase;
};
/** Another step has not begun since. */
const isStill = (phase: Phase) => useUntested.getState().phase === phase;

let opener: Element | null = null;

/** Where the focus goes after the dialog. What it led to may have taken its opener away. */
export const afterUntested = () =>
  opener instanceof HTMLElement && opener.isConnected ? opener : document.querySelector<HTMLElement>('h1');

/** For a button's click, which in WebKit on macOS does not give the button the focus. */
export function openUntested(event: { currentTarget: Element }) {
  opener = event.currentTarget;
  const { phase } = useUntested.getState();
  // A test that still runs is what there is to see.
  useUntested.setState({ open: true, used: true, phase: isRunning(phase) ? phase : { at: 'explain' } });
}

export function closeUntested() {
  const { phase } = useUntested.getState();
  useUntested.setState({ open: false });
  if (phase.at === 'fetching' || phase.at === 'found') {
    // While it closes, the dialog keeps what it says. The answer on its way counts no more.
    enter({ ...phase });
    commands.engine_discard_untested().catch(() => undefined);
  }
}

export async function fetchUntested() {
  const phase = enter({ at: 'fetching' });
  try {
    const found = await commands.engine_fetch_untested();
    if (isStill(phase)) enter({ at: 'found', found });
  } catch (error) {
    if (isStill(phase)) enter({ at: 'failed', error: toIpcError(error) });
  }
}

/** Runs the script. Only after the user has seen what it is. */
export async function acceptUntested(client: QueryClient, script: Script) {
  enter({ at: 'testing', script });
  try {
    const result = await commands.engine_accept_untested(script.sha256);
    enter({ at: 'done', script, result });
    if (!useUntested.getState().open) toastResult(client, script, result);
  } catch (error) {
    enter({ at: 'failed', error: toIpcError(error) });
    if (!useUntested.getState().open) toastError(error);
  }
}

/** Installs the checked pack that has the same script. */
export async function installListed(client: QueryClient, found: Extract<UntestedScript, { kind: 'listed' }>) {
  enter({ at: 'installing', found });
  try {
    const packs = await commands.engine_install_pack(found.pack);
    client.setQueryData(enginePacksQuery.queryKey, packs);
    enter({ at: 'explain' });
    useUntested.setState({ open: false });
    const pack = packs.packs.find((one) => one.id === found.pack);
    // That it is in use now, the host says itself.
    if (pack?.active) return;
    const said = { version: found.version };
    showToast({
      level: 'warning',
      title: i18next.t('notices:untested.kept_title'),
      message:
        pack?.test === 'failed'
          ? i18next.t('notices:untested.not_passed', said)
          : pack?.test === 'unclear'
            ? i18next.t('notices:untested.not_tested', said)
            : i18next.t('notices:untested.not_used', said),
    });
  } catch (error) {
    enter({ at: 'failed', error: toIpcError(error) });
    if (!useUntested.getState().open) toastError(error);
  }
}

function toastResult(client: QueryClient, { version }: Script, { verdict }: UntestedResult) {
  if (verdict === 'passed') {
    showToast({
      level: 'success',
      title: i18next.t('notices:untested.used_title'),
      message: i18next.t('notices:untested.used', { version }),
    });
    return;
  }
  const hasEngine = Boolean(client.getQueryData(engineStatusQuery.queryKey)?.pack);
  // Written out, so that the check of the strings finds them.
  const message = {
    failed: () => i18next.t('notices:untested.failed', { version }),
    unclear: () => i18next.t('notices:untested.unclear', { version }),
  }[verdict]();
  showToast({
    level: 'warning',
    title: hasEngine ? i18next.t('notices:untested.kept_title') : i18next.t('notices:untested.none_title'),
    message,
  });
}
