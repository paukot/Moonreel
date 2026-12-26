// SPDX-License-Identifier: GPL-3.0-or-later
import { Search } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate, useSearchParams } from 'react-router';
import { Input } from '../components/ui/Input';
import { SEARCH_FIELD } from './search';

export function TopBar() {
  const { t } = useTranslation(['a11y', 'common']);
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

  return (
    <header className="flex h-14 shrink-0 items-center bg-surface-1 px-6 controller:h-16">
      <form
        role="search"
        className="w-full max-w-md"
        onSubmit={(event) => {
          event.preventDefault();
          const q = text.trim();
          void navigate(
            { pathname: '/search', search: q ? `?${new URLSearchParams({ q })}` : '' },
            // The same search again takes its own place in the history, or Back would seem dead.
            { replace: pathname === '/search' && q === query },
          );
        }}
      >
        <Input
          id={SEARCH_FIELD}
          type="search"
          label={t('search')}
          hideLabel
          icon={<Search />}
          placeholder={t('common:search_placeholder')}
          autoComplete="off"
          value={text}
          onValueChange={setText}
        />
      </form>
    </header>
  );
}
