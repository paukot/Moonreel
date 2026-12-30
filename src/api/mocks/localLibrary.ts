// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { LibraryRoot } from '../bindings/LibraryRoot';
import type { LocalGroup } from '../bindings/LocalGroup';
import type { LocalMediaFile } from '../bindings/LocalMediaFile';
import type { LocalShow } from '../bindings/LocalShow';
import type { LocalShowSummary } from '../bindings/LocalShowSummary';
import type { ScanSummary } from '../bindings/ScanSummary';
import type { UnmatchedFolder } from '../bindings/UnmatchedFolder';
import { metadataFixture } from './catalog';
import { ON_DISK, showCardFixture } from './rows';

const GB = 1_000_000_000;

/** The shows with files, each of another make, so that every filter keeps some and drops some. */
export const localShowsFixture = (): LocalShow[] =>
  Object.entries(ON_DISK).map(([id, episodes], at) => ({
    card: showCardFixture(Number(id)),
    makeup: {
      folders: [{ root_id: 1, bytes: episodes * (0.4 + at * 0.35) * GB }],
      resolutions: [['1080p'], ['1080p', '720p'], ['2160p'], []][at % 4]!,
      dual_audio: at % 2 === 0,
    },
    watched: [3, 0, 0, 11][at % 4]!,
  }));

const TAGS = { resolution: '1080p', audio_tags: 'Dual Audio', video_codec: 'HEVC', release_group: 'EMBER' };

/** A folder without a show, or with a guess of this one. */
export function unmatchedFixture(group: Partial<LocalGroup>, guess?: number): UnmatchedFolder {
  return {
    group: {
      id: 1,
      root_id: 1,
      rel_path: 'Unknown Fan Project',
      parsed_title: 'Unknown Fan Project',
      parsed_season: null,
      parsed_part: null,
      parsed_year: null,
      inferred_kind: 'series',
      anilist_id: guess ?? null,
      match_status: guess ? 'needs_review' : 'unmatched',
      confidence: null,
      manual: false,
      updated_at: 1,
      ...group,
    },
    guess: metadataFixture.find((show) => show.anilist_id === guess) ?? null,
  };
}

/** The files of a show, named so that the numbers of the cards of Home fit them. */
const filesOf = (
  show: number,
  count: number,
  firstId = show * 100 + 1,
  tags: Partial<LocalMediaFile> = {},
): LocalMediaFile[] =>
  Array.from({ length: count }, (_, idx) => ({
    id: firstId + idx,
    group_id: 1,
    anilist_id: show,
    path: `/run/media/user/data/Downloads/Show S01/[EMBER] Show - ${String(idx + 1).padStart(2, '0')}.mkv`,
    size_bytes: 850_000_000,
    mtime_unix: 1_735_000_000,
    episode: String(idx + 1),
    episode_sort: idx + 1,
    kind: 'episode',
    variant: null,
    sidecar_path: null,
    resolution: null,
    audio_tags: null,
    video_codec: null,
    release_group: null,
    missing: false,
    added_at: 1_735_000_000,
    ...tags,
  }));

export function localLibraryMock() {
  let nextRootId = 2;
  let roots: LibraryRoot[] = [
    {
      id: 1,
      path: '/run/media/user/data/Downloads',
      label: 'Downloads',
      enabled: true,
      last_scanned_at: Math.floor(Date.now() / 1000) - 300,
      files: 41,
      bytes: 38.5 * GB,
    },
  ];

  const unmatched: UnmatchedFolder[] = [
    unmatchedFixture({ id: 99, rel_path: 'Unknown Fan Project OVA', inferred_kind: 'ova' }),
    // Two of one release, whose name AniList does not know.
    unmatchedFixture({ id: 97, rel_path: 'TLK S01-S02/S01', parsed_title: 'TLK', parsed_season: 1 }),
    unmatchedFixture({ id: 98, rel_path: 'TLK S01-S02/S02', parsed_title: 'TLK', parsed_season: 2 }),
    unmatchedFixture({ id: 96, rel_path: 'Lantern', parsed_title: 'Lantern' }, 2),
  ];

  return {
    local_roots_list: (): LibraryRoot[] => roots,
    local_root_add: (): LibraryRoot => {
      const added: LibraryRoot = {
        id: nextRootId++,
        path: `/mnt/anime/folder-${nextRootId}`,
        label: `Anime ${nextRootId}`,
        enabled: true,
        last_scanned_at: null,
        files: 0,
        bytes: 0,
      };
      roots = [...roots, added];
      void emit('moonreel://library/changed', { anilist_id: null });
      return added;
    },
    local_root_remove: ({ rootId }: Record<string, unknown>) => {
      roots = roots.filter((r) => r.id !== Number(rootId));
      void emit('moonreel://library/changed', { anilist_id: null });
      return null;
    },
    local_root_set_enabled: ({ rootId, enabled }: Record<string, unknown>) => {
      roots = roots.map((r) => (r.id === Number(rootId) ? { ...r, enabled: Boolean(enabled) } : r));
      return null;
    },
    local_scan: (): ScanSummary => {
      void emit('moonreel://library/changed', { anilist_id: null });
      return {
        roots_scanned: roots.filter((r) => r.enabled).length,
        files_found: 12,
        files_added: 0,
        files_added_or_updated: 0,
        files_marked_missing: 0,
        groups_total: 2,
        groups_matched: 1,
        groups_unmatched: unmatched.length,
      };
    },
    local_unmatched_list: (): UnmatchedFolder[] => [...unmatched],
    local_group_match: ({ groupId, anilistId }: Record<string, unknown>) => {
      const idx = unmatched.findIndex(({ group }) => group.id === Number(groupId));
      if (idx >= 0 && anilistId != null) unmatched.splice(idx, 1);
      void emit('moonreel://library/changed', { anilist_id: anilistId ?? null });
      return null;
    },
    local_show_files: ({ anilistId }: Record<string, unknown>): LocalMediaFile[] =>
      Number(anilistId) === 999
        ? filesOf(999, 12, 100, TAGS)
        : filesOf(Number(anilistId), ON_DISK[Number(anilistId)] ?? 0),
    local_purge_missing: (): number => 0,
    // A folder that no show was found for. The other has nothing that could be played.
    local_group_files: ({ groupId }: Record<string, unknown>): LocalMediaFile[] =>
      Number(groupId) === 7 || unmatched.some(({ group }) => group.id === Number(groupId))
        ? filesOf(0, 3, Number(groupId) * 100 + 1, { group_id: Number(groupId), anilist_id: null })
        : [],
    local_availability: (): LocalShowSummary[] => [
      {
        anilist_id: 999,
        availability: {
          episode_count: 12,
          movie_count: 0,
          extra_count: 0,
          has_files: true,
          last_added_at: 1_700_000_000,
          total_bytes: 6_400_000_000,
          missing_count: 0,
        },
        info: metadataFixture.find((s) => s.anilist_id === 1) ?? null,
      },
      ...localShowsFixture().map(({ card }) => ({
        anilist_id: card.show.anilist_id,
        availability: card.availability!,
        info: metadataFixture.find((s) => s.anilist_id === card.show.anilist_id) ?? null,
      })),
    ],
    local_shows: localShowsFixture,
    local_reveal_file: () => null,
  };
}
