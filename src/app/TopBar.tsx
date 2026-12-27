// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate, useSearchParams } from 'react-router';
import { SearchField } from '../components/ui/SearchField';
import { DownloadIndicator } from '../features/downloads/DownloadIndicator';
import { UntestedChip } from '../features/engine/UntestedChip';
import { recentSearchesQuery, searchFor, useKeepSearch } from '../features/search/recent';
import { SEARCH_FIELD } from './search';

export function TopBar() {
  const { t } = useTranslation(['a11y', 'common', 'search']);
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const [params] = useSearchParams();
  // What the address searches for. The field follows it, on Back as well.
  const query = pathname === '/search' ? (params.get('q') ?? '') : '';
  const [text, setText] = useState(query);
  const [followed, setFollowed] = useState(query);
  if (query !== followed) {
    setFollowed(query);
    setText(query);
  }
  const recent = useQuery(recentSearchesQuery);
  const keep = useKeepSearch();
  const search = (q: string) => {
    keep(q);
    void navigate(
      q ? searchFor(q) : '/search',
      // The same search again takes its own place in the history, or Back would seem dead.
      { replace: pathname === '/search' && q === query },
    );
  };

  return (
    <header className="flex h-14 shrink-0 items-center gap-4 bg-surface-1 px-6 controller:h-16">
      <form
        role="search"
        className="w-full max-w-md"
        onSubmit={(event) => {
          event.preventDefault();
          search(text.trim());
        }}
      >
        <SearchField
          id={SEARCH_FIELD}
          label={t('search')}
          placeholder={t('common:search_placeholder')}
          value={text}
          onValueChange={setText}
          suggestions={recent.data ?? []}
          suggestionsLabel={t('search:recent')}
          onPick={search}
        />
      </form>
      <div className="ms-auto flex shrink-0 items-center gap-2">
        <UntestedChip />
        <DownloadIndicator />
      </div>
    </header>
  );
}
