// SPDX-License-Identifier: GPL-3.0-or-later
// Takes the newest ani-cli, which nobody has checked for Moonreel (docs/12, The escape hatch).
// Its first button is always the safe one, and has the focus at each step.
import { useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useRef, type ReactNode } from 'react';
import { Trans, useTranslation } from 'react-i18next';
import type { UntestedScript } from '../../api/bindings/UntestedScript';
import { commands } from '../../api/commands';
import { errorText } from '../../app/errorText';
import { useEngineStatus } from '../../app/queries';
import { Button } from '../../components/ui/Button';
import { Dialog } from '../../components/ui/Dialog';
import { useFocusAfter } from '../../components/useHeldFocus';
import { byteSize } from '../units';
import { enginePacksQuery, toastError } from './queries';
import { stepName } from './steps';
import {
  acceptUntested,
  afterUntested,
  closeUntested,
  fetchUntested,
  installListed,
  useUntested,
  type Phase,
} from './untested';

/** Upstream's own list of what has changed. */
const CHANGES = 'https://github.com/pystardust/ani-cli/commits/master/ani-cli';

interface Step {
  title: string;
  body: ReactNode;
  /** The words of the safe button. */
  close: string;
  /** What goes on, left out where nothing does. */
  next?: { label: string; act: () => void };
}

export function UntestedDialog() {
  const { open, used } = useUntested();
  // Its words are asked for only once it is opened. Then it stays, so that it can fade away.
  return used ? <Steps open={open} /> : null;
}

function Steps({ open }: { open: boolean }) {
  const phase = useUntested((store) => store.phase);
  const client = useQueryClient();
  const safe = useRef<HTMLButtonElement>(null);
  // The button that led here is gone with its step.
  const holding = useFocusAfter(() => (open ? safe.current : null));
  const { title, body, close, next } = useStep(phase, client);

  return (
    <Dialog
      open={open}
      onOpenChange={(to) => {
        if (!to) closeUntested();
      }}
      // The steps differ in height, so the second click of a double one can land outside.
      staysOnOutsideClick
      returnFocus={afterUntested}
      title={title}
      actions={
        <div className="contents" {...holding}>
          <Button ref={safe} onClick={once(closeUntested)}>
            {close}
          </Button>
          {next && (
            // Another one at each step: a second Enter must not agree to what was not read.
            <Button key={phase.at} variant="primary" onClick={once(next.act)}>
              {next.label}
            </Button>
          )}
        </div>
      }
    >
      <div aria-live="polite" className="flex flex-col gap-3">
        {body}
      </div>
    </Dialog>
  );
}

/** Leaves out the second click of a double one: it was meant for the step before. */
const once = (act: () => void) => (event: { detail: number }) => {
  if (event.detail < 2) act();
};

function useStep(phase: Phase, client: QueryClient): Step {
  const { t } = useTranslation(['engine', 'common', 'errors']);
  const packs = useQuery(enginePacksQuery).data;
  const pinned = packs?.packs.find((pack) => pack.pinned);
  const hasEngine = Boolean(useEngineStatus().data?.pack);
  const kept = <p>{hasEngine ? t('untested.kept') : t('untested.none')}</p>;

  switch (phase.at) {
    case 'explain':
      return {
        title: t('untested.title'),
        body: (
          <>
            <p>
              <Trans t={t} i18nKey="untested.explain" components={{ strong: <strong /> }} />
            </p>
            <p>{t('untested.explain_test')}</p>
            {pinned && <p>{t('untested.explain_pin')}</p>}
          </>
        ),
        close: t('common:cancel'),
        next: { label: t('untested.fetch'), act: () => void fetchUntested() },
      };
    case 'fetching':
      return { title: t('untested.title'), body: <p>{t('untested.fetching')}</p>, close: t('common:cancel') };
    case 'installing':
      return {
        title: t('untested.listed_title'),
        body: <p>{t('untested.installing')}</p>,
        close: t('common:close'),
      };
    case 'testing':
      return {
        title: t('untested.testing_title', { version: phase.script.version }),
        body: <p>{t('untested.testing')}</p>,
        close: t('common:close'),
      };
    case 'found':
      return found(phase.found);
    case 'done': {
      const { script, result } = phase;
      const { version } = script;
      if (result.verdict === 'passed') {
        return {
          title: t('untested.passed_title', { version }),
          body: <p>{t('untested.passed')}</p>,
          close: t('untested.finish'),
        };
      }
      const why = result.stopped && (
        <p>
          {t('untested.stopped', {
            step: stepName(t, result.stopped.operation),
            reason: errorText(result.stopped.error).title,
          })}
        </p>
      );
      if (result.verdict === 'failed') {
        return {
          title: t('untested.failed_title'),
          body: (
            <>
              <p>{t('untested.failed', { version })}</p>
              {why}
              {kept}
            </>
          ),
          close: t('common:close'),
        };
      }
      return {
        title: t('untested.unclear_title'),
        body: (
          <>
            <p>{t('untested.unclear', { version })}</p>
            {why}
            {kept}
          </>
        ),
        close: t('common:close'),
        next: { label: t('untested.test_again'), act: () => void acceptUntested(client, script) },
      };
    }
    case 'failed': {
      const { error } = phase;
      const text = errorText(error);
      const again = error.retryable || error.code === 'updates.untested_expired';
      return {
        title: text.title,
        body: (
          <>
            <p role="alert" className="flex items-start gap-2">
              <CircleAlert className="text-danger" />
              {text.body}
            </p>
            {text.code && <p className="text-caption text-text-muted">{text.code}</p>}
            {kept}
          </>
        ),
        close: t('common:close'),
        next: again
          ? {
              label: error.retryable ? t('common:retry') : t('untested.fetch_again'),
              act: () => void fetchUntested(),
            }
          : undefined,
      };
    }
  }

  function found(script: UntestedScript): Step {
    const { version } = script;
    if (script.kind === 'listed') {
      return {
        title: t('untested.listed_title'),
        body: (
          <>
            <p>{t('untested.listed', { version })}</p>
            {pinned && <p>{t('untested.listed_pin', { version: pinned.ani_cli_version })}</p>}
          </>
        ),
        close: t('common:close'),
        next: {
          label: pinned ? t('untested.unpin_install') : t('untested.install_listed'),
          act: () => void installListed(client, script),
        },
      };
    }
    if (script.kind === 'installed') {
      if (packs?.testing.includes(script.pack)) {
        return {
          title: t('untested.testing_title', { version }),
          body: <p>{t('untested.known_testing')}</p>,
          close: t('common:close'),
        };
      }
      if (!script.active && !script.is_checked) {
        return {
          title: t('untested.known_title'),
          body: <p>{t('untested.known', { version })}</p>,
          close: t('common:close'),
          next: { label: t('untested.test_again'), act: () => void acceptUntested(client, script) },
        };
      }
      return {
        title: t('untested.same_title'),
        body: <p>{script.active ? t('untested.same', { version }) : t('untested.same_inactive', { version })}</p>,
        close: t('common:close'),
      };
    }
    return {
      title: t('untested.confirm_title', { version }),
      body: (
        <>
          <p>{t('untested.confirm')}</p>
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
            <dt className="text-text-secondary">{t('untested.version')}</dt>
            <dd>{version}</dd>
            <dt className="text-text-secondary">{t('untested.size')}</dt>
            <dd>{byteSize(script.size)}</dd>
            <dt className="text-text-secondary">{t('untested.checksum')}</dt>
            <dd className="min-w-0 wrap-anywhere select-text">{script.sha256}</dd>
          </dl>
          <div>
            <Button onClick={() => commands.app_open_external(CHANGES).catch(toastError)}>
              {t('untested.changes')}
            </Button>
          </div>
        </>
      ),
      close: t('untested.discard'),
      next: { label: t('untested.use'), act: () => void acceptUntested(client, script) },
    };
  }
}
