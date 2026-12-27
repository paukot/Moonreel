// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Engine (docs/02, Engine page): how the engine does, its updates, the newest
// ani-cli, and the versions on this computer.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleMinus,
  CircleX,
  Pin,
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import { useId, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { EnginePack } from '../../api/bindings/EnginePack';
import type { EnginePacks } from '../../api/bindings/EnginePacks';
import type { EngineStatus } from '../../api/bindings/EngineStatus';
import type { SelfTest } from '../../api/bindings/SelfTest';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useEngineStatus } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Skeleton } from '../../components/ui/Skeleton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { enginePacksQuery, toastError, usePackChange } from '../../features/engine/queries';
import { newerPack, standing, triedPack, type Standing } from '../../features/engine/state';
import { stepName, STEPS } from '../../features/engine/steps';
import { openUntested } from '../../features/engine/untested';
import { timeAgo } from '../../features/time';
import { secondsLong } from '../../features/units';
import { SwitchRow } from './rows';

export function EnginePage() {
  const status = useEngineStatus();
  const packs = useQuery(enginePacksQuery);
  if (packs.data && status.data) {
    return (
      <>
        <Status status={status.data} packs={packs.data} />
        <Updates packs={packs.data} />
        <Newest packs={packs.data} />
        <Versions packs={packs.data} />
      </>
    );
  }
  const error = status.error ?? packs.error;
  if (error) {
    return (
      <LoadError
        // Why the engine did not start says more than that its packs cannot be read.
        error={status.data?.problem ?? error}
        busy={status.isFetching || packs.isFetching}
        onAction={() => {
          void status.refetch();
          void packs.refetch();
        }}
      />
    );
  }
  return (
    <Waiting on="computer">
      <Skeleton className="h-48 w-full" />
      <Skeleton className="h-32 w-full" />
    </Waiting>
  );
}

function Section({ title, help, children }: { title: string; help?: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-2">
      <h3 id={id} tabIndex={-1} className="rounded-sm text-heading">
        {title}
      </h3>
      {help && <p className="text-text-secondary">{help}</p>}
      {children}
    </section>
  );
}

function Card({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col gap-4 rounded-md bg-surface-2 p-4 wrap-anywhere light:border light:border-border">
      {children}
    </div>
  );
}

// Status

const LOOKS: Record<Standing, { Icon: LucideIcon; colour: string }> = {
  missing: { Icon: CircleX, colour: 'text-danger' },
  untested: { Icon: TriangleAlert, colour: 'text-warning' },
  broken: { Icon: CircleX, colour: 'text-danger' },
  limited: { Icon: TriangleAlert, colour: 'text-warning' },
  unused: { Icon: CircleDashed, colour: 'text-text-secondary' },
  working: { Icon: CircleCheck, colour: 'text-success' },
};

/** Why it is as it is, in a sentence. */
function useReason(state: Standing, { limited_by, problem }: EngineStatus, packs: EnginePacks): string {
  const { t } = useTranslation('engine');
  // Written out, so that the check of the strings finds them.
  return {
    missing: () => (problem ? errorText(problem).body : ''),
    untested: () => {
      if (!packs.works) return t('status.body.untested_broken');
      // Also with automatic updates off, but not in a build that trusts no list.
      return packs.can_check ? t('status.body.untested_until') : t('status.body.untested');
    },
    broken: () => t('status.body.broken'),
    limited: () =>
      ({
        no_bridge: () => t('status.body.limited_no_bridge'),
        mismatch: () => t('status.body.limited_mismatch'),
        forced: () => t('status.body.limited_forced'),
      })[limited_by ?? 'no_bridge'](),
    unused: () => t('status.body.unused'),
    working: () => t('status.body.working'),
  }[state]();
}

function Status({ status, packs }: { status: EngineStatus; packs: EnginePacks }) {
  const { t } = useTranslation('engine');
  const state = standing(status, packs);
  const { Icon, colour } = LOOKS[state];
  const reason = useReason(state, status, packs);
  const heading = useRef<HTMLParagraphElement>(null);
  // Repair and Remove go away once they have done it.
  const holding = useFocusAfter(() => heading.current);

  const test = useMutation({ mutationFn: commands.engine_self_test, onError: toastError });
  const active = packs.packs.find((pack) => pack.active);
  const words = {
    missing: () => t('status.missing'),
    untested: () => t('status.untested'),
    broken: () => t('status.broken'),
    limited: () => t('status.limited'),
    unused: () => t('status.unused'),
    working: () => t('status.working'),
  }[state]();
  const last = status.last_use;
  // Also one that this page did not start, or no longer knows of.
  const isTesting = test.isPending || Boolean(active && packs.testing.includes(active.id));
  const result = test.data?.pack === status.pack ? test.data : undefined;

  return (
    <Section title={t('status.heading')}>
      <Card>
        <div role="status" className="flex flex-col gap-1">
          <p ref={heading} tabIndex={-1} className="flex items-center gap-2 rounded-sm text-title">
            <Icon className={colour} />
            {words}
          </p>
          <p className="max-w-prose text-text-secondary">{reason}</p>
          {last && (
            <p className="text-text-secondary">
              {last.code === null
                ? t('status.last_ok', { when: timeAgo(last.at) })
                : t('status.last_failed', { when: timeAgo(last.at), reason: errorText({ code: last.code }).title })}
            </p>
          )}
        </div>
        {status.pack && (
          <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1">
            <Fact name={t('status.facts.version')}>{status.ani_cli_version}</Fact>
            <Fact name={t('status.facts.pack')}>{status.pack}</Fact>
            <Fact name={t('status.facts.mode')}>
              {status.mode === 'bridge' ? t('status.mode.bridge') : t('status.mode.fallback')}
            </Fact>
            <Fact name={t('status.facts.runtime')}>{[status.shell, status.curl].filter(Boolean).join(' · ')}</Fact>
          </dl>
        )}
        <div className="flex flex-wrap items-center gap-2" {...holding}>
          {state === 'missing' ? (
            <Repair />
          ) : (
            <Button loading={isTesting} onClick={() => test.mutate()}>
              {t('test.open')}
            </Button>
          )}
          {state === 'untested' && active && <RemovePack pack={active} label={t('status.leave_untested')} />}
        </div>
        {state !== 'missing' && (
          <div>
            <p className="text-caption text-text-secondary">{t('test.help')}</p>
            <div role="status" className="not-empty:mt-4">
              {isTesting ? <p>{t('test.running')}</p> : result && <TestResult test={result} />}
            </div>
          </div>
        )}
      </Card>
    </Section>
  );
}

/**
 * Only while the engine is missing, and with it goes what it said. The button beside it is another
 * one: a second click must not start a test.
 */
function Repair() {
  const { t } = useTranslation('engine');
  const client = useQueryClient();
  const repair = useMutation({
    mutationFn: commands.engine_repair,
    onSuccess: (now) => {
      client.setQueryData(['engine_status'], now);
      void client.invalidateQueries({ queryKey: enginePacksQuery.queryKey });
    },
  });
  return (
    <>
      <Button loading={repair.isPending} onClick={() => repair.mutate()}>
        {t('status.repair')}
      </Button>
      {repair.isError && (
        <p role="alert" className="flex w-full items-start gap-2">
          <CircleAlert className="text-danger" />
          {toIpcError(repair.error).code === 'engine.pack_revoked'
            ? t('status.repair_revoked')
            : t('status.repair_failed')}
        </p>
      )}
    </>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <>
      <dt className="text-text-secondary">{name}</dt>
      <dd className="min-w-0 wrap-anywhere">{children}</dd>
    </>
  );
}

function TestResult({ test }: { test: SelfTest }) {
  const { t } = useTranslation(['engine', 'common', 'errors']);
  const failed = test.steps.some((step) => step.error);
  return (
    <div className="flex flex-col gap-2">
      <p className="text-label">{failed ? t('test.failed') : t('test.passed')}</p>
      <ul className="flex flex-col gap-1">
        {STEPS.map((name) => {
          const step = test.steps.find((one) => one.operation === name);
          const Icon = !step ? CircleMinus : step.error ? CircleX : CircleCheck;
          return (
            <li key={name} className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <Icon
                className={
                  !step ? 'size-5 text-text-secondary' : step.error ? 'size-5 text-danger' : 'size-5 text-success'
                }
              />
              <span className="min-w-28">{stepName(t, name)}</span>
              <span className="text-text-secondary">
                {!step ? t('test.step_skipped') : step.error ? t('test.step_failed') : t('test.step_passed')}
              </span>
              {step && <span className="text-numeric text-text-secondary">{secondsLong(step.duration_ms / 1000)}</span>}
              {step?.error && <span className="w-full ps-8 text-text-secondary">{errorText(step.error).body}</span>}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

// Updates

function Updates({ packs }: { packs: EnginePacks }) {
  const { t } = useTranslation('engine');
  const client = useQueryClient();
  // Why it failed becomes a line of its own below.
  const check = usePackChange(commands.engine_check_updates, {
    onError: () => void client.invalidateQueries({ queryKey: enginePacksQuery.queryKey }),
  });
  const install = usePackChange(commands.engine_install_pack);
  const unpin = usePackChange(() => commands.engine_use_pack(null));
  const checkButton = useRef<HTMLButtonElement>(null);
  const state = useRef<HTMLDivElement>(null);
  // A build without keys has no button that stays.
  const holding = useFocusAfter(() => checkButton.current ?? state.current);

  const newer = newerPack(packs);
  const pinned = packs.packs.find((pack) => pack.pinned);
  const isCurrent =
    packs.can_check && !newer && !packs.needs_app && !pinned && !packs.check_error && packs.checked_at !== null;
  const update = newer && !pinned && offerOf(newer);

  return (
    <Section title={t('updates.heading')}>
      {packs.can_check && (
        <ul>
          <SwitchRow setting="engine.auto_update" label={t('updates.auto.label')} help={t('updates.auto.help')} />
        </ul>
      )}
      <Card>
        <div ref={state} tabIndex={-1} role="status" className="flex flex-col gap-2 rounded-sm">
          <p className="max-w-prose">
            {!packs.can_check
              ? t('updates.none')
              : packs.checked_at === null
                ? t('updates.never')
                : t('updates.checked', { when: timeAgo(packs.checked_at) })}
          </p>
          {isCurrent && <p className="text-text-secondary">{t('updates.current')}</p>}
          {packs.check_error && (
            <p className="flex items-start gap-2">
              <CircleAlert className="text-warning" />
              {errorText(packs.check_error).body}
            </p>
          )}
          {update && <p>{update.text}</p>}
          {packs.needs_app && <p>{t('updates.needs_app', { version: packs.needs_app.version })}</p>}
          {pinned && (
            <p>
              {packs.can_check
                ? t('updates.pinned', { version: pinned.ani_cli_version })
                : t('updates.pinned_here', { version: pinned.ani_cli_version })}
            </p>
          )}
        </div>
        <div className="flex flex-wrap gap-2 empty:hidden" {...holding}>
          {packs.can_check && (
            <Button ref={checkButton} loading={check.isPending} onClick={() => check.mutate()}>
              {t('updates.check')}
            </Button>
          )}
          {newer && update && update.label && (
            <Button variant="primary" loading={install.isPending} onClick={() => install.mutate(newer.id)}>
              {update.label}
            </Button>
          )}
          {pinned && (
            <Button loading={unpin.isPending} onClick={() => unpin.mutate()}>
              {t('updates.unpin')}
            </Button>
          )}
        </div>
      </Card>
    </Section>
  );

  function offerOf({ id, installed, test, ani_cli_version: version }: EnginePack): { text: string; label?: string } {
    if (packs.testing.includes(id)) return { text: t('updates.testing', { version }) };
    if (!installed) return { text: t('updates.available', { version }), label: t('updates.install') };
    if (test === 'failed') return { text: t('updates.not_passed', { version }), label: t('updates.test_again') };
    if (test === 'unclear') return { text: t('updates.unclear', { version }), label: t('updates.test_again') };
    return { text: t('updates.waiting', { version }), label: t('updates.test_and_use') };
  }
}

// The newest ani-cli

function Newest({ packs }: { packs: EnginePacks }) {
  const { t } = useTranslation('engine');
  return (
    <Section title={t('newest.heading')}>
      <Card>
        <p className="max-w-prose">{t('newest.body')}</p>
        <LastTry packs={packs} />
        <div>
          <Button onClick={openUntested}>{t('newest.open')}</Button>
        </div>
      </Card>
    </Section>
  );
}

/** How the last one did that the user has taken, also after a restart. */
function LastTry({ packs }: { packs: EnginePacks }) {
  const { t } = useTranslation('engine');
  const tried = triedPack(packs) ?? packs.packs.find((pack) => pack.origin === 'untested');
  if (!tried) return null;
  if (packs.testing.includes(tried.id)) {
    return <p className="text-text-secondary">{t('newest.testing', { version: tried.ani_cli_version })}</p>;
  }
  if (!tried.tested_at) return null;
  const said = { when: timeAgo(tried.tested_at), version: tried.ani_cli_version };
  return (
    <p className="text-text-secondary">
      {tried.test === 'passed'
        ? t('newest.works', said)
        : tried.test !== 'failed'
          ? t('newest.unclear', said)
          : tried.active
            ? t('newest.broken', said)
            : t('newest.failed', said)}
    </p>
  );
}

// The versions

function Versions({ packs }: { packs: EnginePacks }) {
  const { t } = useTranslation('engine');
  const list = useRef<HTMLUListElement>(null);
  const [said, setSaid] = useState('');
  const use = usePackChange((id: string) => commands.engine_use_pack(id), {
    onDone: (_, id) => setSaid(t('packs.used', { pack: id })),
  });
  // The buttons of a version change with what becomes of it.
  const holding = useFocusAfter(() => list.current);

  return (
    <Section title={t('packs.heading')} help={t('packs.help')}>
      <ul
        ref={list}
        tabIndex={-1}
        aria-label={t('packs.heading')}
        className="flex flex-col gap-2 rounded-md"
        {...holding}
      >
        {packs.packs.map((pack) => (
          <li
            key={pack.id}
            className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-md bg-surface-2 p-4 light:border light:border-border"
          >
            <div className="min-w-60 flex-1 wrap-anywhere">
              <p className="flex flex-wrap items-center gap-2">
                <span className="text-body-lg">{pack.id}</span>
                {pack.active && (
                  <Badge icon={<CircleCheck className="size-4 text-success" />}>{t('packs.active')}</Badge>
                )}
                {pack.pinned && <Badge icon={<Pin className="size-4" />}>{t('packs.pinned')}</Badge>}
                {pack.state === 'revoked' && (
                  <Badge icon={<CircleX className="size-4 text-danger" />}>{t('packs.revoked')}</Badge>
                )}
              </p>
              <p className="text-text-secondary">{aboutPack(pack).join(' · ')}</p>
            </div>
            {canUse(pack) && (
              <Button
                aria-label={t('packs.use_name', { pack: pack.id })}
                loading={use.isPending && use.variables === pack.id}
                onClick={() => use.mutate(pack.id)}
              >
                {t('packs.use')}
              </Button>
            )}
            {pack.installed && pack.removable && !pack.active && (
              <RemovePack
                pack={pack}
                label={t('packs.remove')}
                name={t('packs.remove_name', { pack: pack.id })}
                onRemoved={() => setSaid(t('packs.removed', { pack: pack.id }))}
              />
            )}
          </li>
        ))}
      </ul>
      <p role="status" className="sr-only">
        {said}
      </p>
    </Section>
  );

  /** An untested one is taken on its own way, which tests it first. */
  function canUse({ active, origin, state }: EnginePack) {
    return !active && origin !== 'untested' && state !== 'revoked';
  }

  function aboutPack({ id, origin, installed, test }: EnginePack): string[] {
    const from = {
      bundled: () => t('packs.origin.bundled'),
      signed: () => t('packs.origin.signed'),
      untested: () => t('packs.origin.untested'),
    }[origin]();
    const result = packs.testing.includes(id)
      ? t('packs.test.running')
      : test &&
        {
          passed: () => t('packs.test.passed'),
          failed: () => t('packs.test.failed'),
          unclear: () => t('packs.test.unclear'),
        }[test]();
    return [from, ...(installed ? [] : [t('packs.not_installed')]), ...(result ? [result] : [])];
  }
}

/** Asks once. The untested engine in use can go too: a checked one takes its place. */
function RemovePack({
  pack,
  label,
  name,
  onRemoved,
}: {
  pack: EnginePack;
  label: string;
  name?: string;
  onRemoved?: () => void;
}) {
  const { t } = useTranslation(['engine', 'common']);
  const [asking, setAsking] = useState(false);
  const remove = usePackChange(commands.engine_remove_pack, { onDone: onRemoved });
  return (
    <Dialog
      open={asking}
      onOpenChange={setAsking}
      trigger={
        <Button aria-label={name} loading={remove.isPending}>
          {label}
        </Button>
      }
      title={pack.active ? t('packs.leave_title') : t('packs.remove_title')}
      actions={
        <>
          <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
          <Button
            variant="danger"
            onClick={() => {
              setAsking(false);
              remove.mutate(pack.id);
            }}
          >
            {label}
          </Button>
        </>
      }
    >
      <p>{pack.active ? t('packs.leave_body') : t('packs.remove_body', { pack: pack.id })}</p>
    </Dialog>
  );
}
