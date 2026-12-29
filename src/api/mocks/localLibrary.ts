// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { DiscoverQuery } from '../bindings/DiscoverQuery';
import type { DiscoverResponse } from '../bindings/DiscoverResponse';
import type { LibraryRoot } from '../bindings/LibraryRoot';
import type { LocalGroup } from '../bindings/LocalGroup';
import type { LocalMediaFile } from '../bindings/LocalMediaFile';
import type { LocalShowSummary } from '../bindings/LocalShowSummary';
import type { ScanSummary } from '../bindings/ScanSummary';
import { metadataFixture } from './catalog';

export function localLibraryMock() {
  let nextRootId = 2;
  let roots: LibraryRoot[] = [
    {
      id: 1,
      path: '/run/media/user/data/Downloads',
      label: 'Downloads',
      enabled: true,
      last_scanned_at: Math.floor(Date.now() / 1000) - 300,
    },
  ];

  const unmatched: LocalGroup[] = [
    {
      id: 99,
      root_id: 1,
      rel_path: 'Unknown Fan Project OVA',
      parsed_title: 'Unknown Fan Project',
      parsed_season: null,
      parsed_part: null,
      parsed_year: null,
      inferred_kind: 'ova',
      anilist_id: null,
      match_status: 'unmatched',
      confidence: null,
      manual: false,
      updated_at: Math.floor(Date.now() / 1000) - 300,
    },
  ];

  const filesByShow: Record<number, LocalMediaFile[]> = {
    999: Array.from({ length: 12 }, (_, idx) => ({
      id: 100 + idx,
      group_id: 1,
      anilist_id: 999,
      path: `/run/media/user/data/Downloads/Show S01/[EMBER] Show - ${String(idx + 1).padStart(2, '0')}.mkv`,
      size_bytes: 850_000_000,
      mtime_unix: 1_735_000_000,
      episode: String(idx + 1),
      episode_sort: idx + 1,
      kind: 'episode' as const,
      variant: null,
      sidecar_path: null,
      resolution: '1080p',
      audio_tags: 'Dual Audio',
      video_codec: 'HEVC',
      release_group: 'EMBER',
      missing: false,
      added_at: 1_735_000_000,
    })),
  };

  return {
    catalog_discover: ({ filter }: Record<string, unknown>): DiscoverResponse => {
      const q = (filter ?? {}) as Partial<DiscoverQuery>;
      const search = q.search?.trim().toLowerCase() ?? '';
      const shows = metadataFixture.filter((show) => {
        if (search) {
          const hay = [show.title_english, show.title_romaji, show.title_native]
            .filter(Boolean)
            .join(' ')
            .toLowerCase();
          if (!hay.includes(search)) return false;
        }
        if (q.format && show.format !== q.format) return false;
        if (q.genre && !show.genres.includes(q.genre)) return false;
        return true;
      });
      return {
        shows,
        current_page: q.page ?? 1,
        has_next_page: false,
        total: shows.length,
      };
    },
    local_roots_list: (): LibraryRoot[] => roots,
    local_root_add: (): LibraryRoot => {
      const added: LibraryRoot = {
        id: nextRootId++,
        path: `/mnt/anime/folder-${nextRootId}`,
        label: `Anime ${nextRootId}`,
        enabled: true,
        last_scanned_at: null,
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
        files_added_or_updated: 0,
        files_marked_missing: 0,
        groups_total: 2,
        groups_matched: 1,
        groups_unmatched: unmatched.length,
      };
    },
    local_unmatched_list: (): LocalGroup[] => unmatched,
    local_group_match: ({ groupId, anilistId }: Record<string, unknown>) => {
      const idx = unmatched.findIndex((g) => g.id === Number(groupId));
      if (idx >= 0 && anilistId != null) unmatched.splice(idx, 1);
      void emit('moonreel://library/changed', { anilist_id: anilistId ?? null });
      return null;
    },
    local_show_files: ({ anilistId }: Record<string, unknown>): LocalMediaFile[] =>
      filesByShow[Number(anilistId)] ?? [],
    local_show_groups: (): LocalGroup[] => [],
    local_purge_missing: (): number => 0,
    local_group_files: (): LocalMediaFile[] => [],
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
    ],
    local_reveal_file: () => null,
  };
}
