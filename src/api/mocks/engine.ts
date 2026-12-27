// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { CommandError } from '../bindings/CommandError';
import type { EnginePack } from '../bindings/EnginePack';
import type { EnginePacks } from '../bindings/EnginePacks';
import type { EngineStatus } from '../bindings/EngineStatus';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { HealthBanner } from '../bindings/HealthBanner';
import type { ProjectMessage } from '../bindings/ProjectMessage';
import type { SelfTest } from '../bindings/SelfTest';
import type { Settings } from '../bindings/Settings';
import type { SourceShow } from '../bindings/SourceShow';
import type { UntestedResult } from '../bindings/UntestedResult';
import type { UntestedScript } from '../bindings/UntestedScript';

/** An engine with a made-up pack that runs in bridge mode. */
export const engineStatusFixture: EngineStatus = {
  pack: '0.0.0-fixture-1',
  ani_cli_version: '0.0.0',
  origin: 'bundled',
  mode: 'bridge',
  limited_by: null,
  problem: null,
  last_use: { at: 1_766_780_000, code: null },
  mode_scope: 'links',
  shell: '/usr/bin/sh',
  curl: '/usr/bin/curl',
  user_agent: 'Fixture/1.0',
};

/** The bundled pack in use, and an older one that was installed before it. */
export const enginePacksFixture: EnginePacks = {
  works: true,
  can_check: true,
  packs: [
    {
      id: '0.0.0-fixture-1',
      ani_cli_version: '0.0.0',
      origin: 'bundled',
      state: 'current',
      released_at: 1_766_700_000,
      installed: true,
      active: true,
      pinned: false,
      test: null,
      tested_at: null,
      activated_at: 1_766_700_500,
      removable: false,
    },
    {
      id: '0.0.0-fixture-0',
      ani_cli_version: '0.0.0',
      origin: 'signed',
      state: 'superseded',
      released_at: 1_764_100_000,
      installed: true,
      active: false,
      pinned: false,
      test: 'passed',
      tested_at: 1_764_200_000,
      activated_at: 1_764_200_000,
      removable: true,
    },
  ],
  testing: [],
  checked_at: 1_766_780_000,
  checked_recently: true,
  check_error: null,
  list_date: 1_766_700_000,
  available: null,
  needs_app: null,
};

/** Shows with an AniList ID, and one that is only known by a local ID. */
export const searchFixture: SourceShow[] = [
  {
    source_ref: { provider: 'fixture', kind: { type: 'bridge', token: '1:a:1' } },
    title: 'The Lantern Keeper',
    anilist_id: 1,
    local_id: null,
    mal_id: 1,
  },
  {
    source_ref: { provider: 'fixture', kind: { type: 'fallback', query: 'lantern', index: 2, title: 'Paper Harbour' } },
    title: 'Paper Harbour',
    anilist_id: null,
    local_id: 7,
    mal_id: null,
  },
  {
    source_ref: { provider: 'fixture', kind: { type: 'bridge', token: '2:a:2' } },
    title: 'The Lantern Keeper: Second Watch',
    anilist_id: 2,
    local_id: null,
    mal_id: 2,
  },
];

export const episodesFixture: EpisodeNumber[] = ['1', '2', '2.5', '3'];

export const selfTestFixture: SelfTest = {
  pack: '0.0.0-fixture-1',
  mode: 'bridge',
  steps: [
    { operation: 'search', duration_ms: 420 },
    { operation: 'episodes', duration_ms: 310 },
    { operation: 'resolve', duration_ms: 1840 },
  ],
};

export const untestedScriptFixture: UntestedScript = {
  kind: 'unchecked',
  version: '0.1.0',
  sha256: '5f0c3a1b9d2e4f6a8b7c0d1e2f3a4b5c6d7e8f901a2b3c4d5e6f708192a3b4c5',
  size: 34_145,
};

/** The pack the newest ani-cli becomes once the user has taken it. */
export const untestedPackFixture: EnginePack = {
  id: 'untested-5f0c3a1b9d2e',
  ani_cli_version: '0.1.0',
  origin: 'untested',
  state: 'unlisted',
  released_at: null,
  installed: true,
  active: false,
  pinned: false,
  test: null,
  tested_at: null,
  activated_at: null,
  removable: true,
};

/** A checked pack that is newer than the one in use. */
export const newerPackFixture: EnginePack = {
  id: '0.0.1-fixture-1',
  ani_cli_version: '0.0.1',
  origin: 'signed',
  state: 'current',
  released_at: 1_766_790_000,
  installed: false,
  active: false,
  pinned: false,
  test: null,
  tested_at: null,
  activated_at: null,
  removable: false,
};

/** How the engine is when the page comes to it, and what becomes of what the page asks for. */
export interface EngineScene {
  status?: Partial<EngineStatus>;
  packs?: Partial<EnginePacks>;
  /** The health banner is due. */
  due?: boolean;
  messages?: ProjectMessage[];
  /** What a check finds: a newer pack, or why it or the installation after it fails. Left out, there is nothing newer. */
  check?: EnginePack | CommandError;
  /** What the newest ani-cli turns out to be. */
  found?: UntestedScript | CommandError;
  /** How its test ends, or why it is not taken. */
  tried?: UntestedResult | CommandError;
  test?: Omit<SelfTest, 'pack'>;
  /** What never answers. */
  slow?: ('test' | 'check' | 'fetch' | 'accept')[];
}

/** Its rule for a newer pack, for the made-up lists. */
function availableIn(packs: EnginePack[]): EnginePacks['available'] {
  const active = packs.find((pack) => pack.active);
  if (active?.origin === 'untested') return null;
  const [newest] = packs
    .filter((pack) => pack.state === 'current' && pack.origin !== 'untested')
    .sort((a, b) => (b.released_at ?? 0) - (a.released_at ?? 0));
  // Without an engine, the one that comes with the app is damaged, and only a repair brings it back.
  if (!active && newest?.origin === 'bundled') return null;
  return newest && !newest.active ? { pack: newest.id, version: newest.ani_cli_version } : null;
}

const now = () => Math.floor(Date.now() / 1000);
const isError = (answer: object): answer is CommandError => 'code' in answer;
const refused = (code: string): Promise<never> => Promise.reject({ code, retryable: false } satisfies CommandError);
const never = () => new Promise<never>(() => {});

/** The engine and its updates, which remember what was done as the host does. */
export function engineMock(scene: EngineScene, settings: () => Settings) {
  let status: EngineStatus = { ...engineStatusFixture, ...scene.status };
  const packed = { ...enginePacksFixture, ...scene.packs };
  let packs: EnginePacks = { ...packed, available: packed.available ?? availableIn(packed.packs) };
  let banner: HealthBanner | null = scene.due ? { level: 'warning', code: 'engine.source_changed' } : null;
  let held: Extract<UntestedScript, { kind: 'unchecked' }> | undefined;

  const change = (list: EnginePack[], more: Partial<EnginePacks> = {}) => {
    packs = { ...packs, ...more, packs: list, available: availableIn(list) };
    // The page's listeners are there by the time it asks for a change.
    queueMicrotask(() => void emit('moonreel://engine/packs', null));
    return packs;
  };
  const setStatus = (more: Partial<EngineStatus>) => {
    status = { ...status, ...more };
    queueMicrotask(() => void emit('moonreel://engine/status', status));
  };
  const clearBanner = () => {
    banner = null;
    queueMicrotask(() => void emit('moonreel://engine/health-banner', null));
  };
  /** A test that goes on, also for a page that is loaded again. */
  const neverTested = (list: EnginePack[], id: string | null) => {
    change(list, { testing: id === null ? [] : [id] });
    return never();
  };
  const find = (id: unknown) => packs.packs.find((pack) => pack.id === id);
  const toast = (version: string) =>
    queueMicrotask(
      () =>
        void emit('moonreel://notify/toast', { code: 'updates.engine_updated', params: { version }, level: 'success' }),
    );

  /** Makes a pack the active one, as a test that passed or the user's word does. */
  const activate = (next: EnginePack, { pinned = false, passed = false } = {}) => {
    const taken: EnginePack = {
      ...next,
      installed: true,
      active: true,
      activated_at: now(),
      pinned,
      removable: next.origin === 'untested',
      ...(passed && { test: 'passed' as const, tested_at: now() }),
    };
    const others = packs.packs
      // An untested one that was left goes.
      .filter((pack) => pack.id !== next.id && !(pack.origin === 'untested' && pack.active))
      .map((pack) => ({
        ...pack,
        active: false,
        pinned: false,
        removable: pack.installed && pack.origin !== 'bundled',
      }));
    const untested = next.origin === 'untested';
    setStatus({
      pack: next.id,
      ani_cli_version: next.ani_cli_version,
      origin: next.origin,
      mode: untested ? 'fallback' : 'bridge',
      limited_by: untested ? 'no_bridge' : null,
      problem: null,
      last_use: passed ? { at: now(), code: null } : null,
    });
    if (passed) clearBanner();
    return change([taken, ...others], { works: passed || !banner });
  };
  /** The newest pack takes over. Its test runs now, unless it has passed one before. */
  const update = (pack: EnginePack) => {
    toast(pack.ani_cli_version);
    return activate(pack, { passed: pack.test !== 'passed' });
  };
  const checked = () => packs.packs.filter((pack) => pack.installed && pack.origin !== 'untested');

  return {
    banner: () => banner,
    status: () => status,
    answers: {
      engine_status: () => status,
      engine_packs: () => packs,
      engine_self_test: () => {
        if (scene.slow?.includes('test')) return neverTested(packs.packs, status.pack);
        const test: SelfTest = { ...(scene.test ?? selfTestFixture), pack: status.pack };
        const failure = test.steps.find((step) => step.error)?.error;
        const at = now();
        setStatus({ last_use: { at, code: failure?.code ?? null } });
        change(
          packs.packs.map((pack) =>
            pack.active ? { ...pack, test: failure ? 'failed' : 'passed', tested_at: at } : pack,
          ),
          { works: !failure },
        );
        if (!failure) clearBanner();
        return test;
      },
      engine_check_updates: () => {
        if (scene.slow?.includes('check')) return never();
        if (!packs.can_check) return refused('updates.manifest_unreachable');
        const found = scene.check;
        const answered = { checked_at: now(), checked_recently: true, check_error: null };
        if (found && isError(found)) {
          const isListed = found.code === 'updates.pack_install_failed';
          change(packs.packs, isListed ? answered : { check_error: found, checked_recently: false });
          return Promise.reject(found);
        }
        if (!found || find(found.id)?.active) return change(packs.packs, answered);
        const pinned = packs.packs.some((pack) => pack.pinned);
        if (pinned || !settings()['engine.auto_update']) {
          const listed = find(found.id) ? packs.packs : [found, ...packs.packs];
          return change(listed, answered);
        }
        packs = { ...packs, ...answered };
        return update(find(found.id) ?? found);
      },
      engine_install_pack: ({ id }: Record<string, unknown>) => {
        const pack = find(id);
        if (!pack) return refused('updates.pack_unknown');
        if (pack.state !== 'current') return refused('updates.pack_not_newest');
        // A pin on another one goes with it.
        return update(pack);
      },
      engine_use_pack: ({ id }: Record<string, unknown>) => {
        if (id === null) {
          change(packs.packs.map((one) => ({ ...one, pinned: false })));
          const newest = find(packs.available?.pack);
          return newest && settings()['engine.auto_update'] ? update(newest) : packs;
        }
        const pack = find(id);
        if (!pack) return refused('updates.pack_unknown');
        return activate(pack, { pinned: true });
      },
      engine_remove_pack: ({ id }: Record<string, unknown>) => {
        const pack = find(id);
        if (!pack) return refused('updates.pack_unknown');
        if (!pack.removable) return refused('updates.pack_in_use');
        if (pack.active) activate(checked()[0]);
        return change(packs.packs.filter((one) => one.id !== id));
      },
      engine_fetch_untested: () => {
        if (scene.slow?.includes('fetch')) return never();
        const found = scene.found ?? untestedScriptFixture;
        if (isError(found)) return Promise.reject(found);
        if (found.kind === 'unchecked') held = found;
        return found;
      },
      engine_discard_untested: () => {
        held = undefined;
        return null;
      },
      engine_accept_untested: ({ sha256 }: Record<string, unknown>) => {
        const known = find(untestedPackFixture.id);
        if (held?.sha256 !== sha256 && !known) return refused('updates.untested_expired');
        held = undefined;
        if (scene.slow?.includes('accept')) {
          return neverTested(known ? packs.packs : [untestedPackFixture, ...packs.packs], untestedPackFixture.id);
        }
        const result = scene.tried ?? { verdict: 'passed', stopped: null };
        if (isError(result)) return Promise.reject(result);
        const pack = { ...untestedPackFixture, test: result.verdict, tested_at: now() };
        if (result.verdict === 'passed') activate(pack, { passed: true });
        else change([pack, ...packs.packs.filter((one) => one.id !== pack.id)]);
        return result;
      },
      engine_repair: () => {
        if (status.problem) {
          const bundled = checked().find((pack) => pack.origin === 'bundled' && pack.state !== 'revoked');
          if (!bundled) return Promise.reject(status.problem);
          activate(bundled);
        }
        return status;
      },
    },
  };
}
