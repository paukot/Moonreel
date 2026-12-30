// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { Button } from '../../components/ui/Button';
import { useSetting } from './useSetting';

const LANGUAGES = {
  english: 'general.titles.english',
  romaji: 'general.titles.romaji',
  native: 'general.titles.native',
} as const satisfies Record<TitleLanguage, string>;

/** Before the first sync, while an account shows its titles in another language than Moonreel. */
export function TitlesOffer({ theirs, service }: { theirs: TitleLanguage; service: string }) {
  const { t } = useTranslation('settings');
  const { value, write } = useSetting('ui.title_language');
  if (value === theirs) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <p className="text-body text-text-secondary">
        {t('trackers.titles_offer', { service, theirs: t(LANGUAGES[theirs]), ours: t(LANGUAGES[value]) })}
      </p>
      <Button onClick={() => write(theirs)}>{t('trackers.take_titles', { theirs: t(LANGUAGES[theirs]) })}</Button>
    </div>
  );
}
