// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → General: appearance, startup screen, search memory, and controller / Steam Deck
// settings (docs/09-settings.md).
import { useTranslation } from 'react-i18next';
import { SettingGroup } from '../../components/SettingGroup';
import languages from '../../locales/languages.json';
import { HomeRows } from './HomeRows';
import { percent } from './percent';
import { SelectRow, SwitchRow } from './rows';

/** `ui.text_scale`: 90 to 150 in steps of 10 (docs/09). */
const TEXT_SIZES = [90, 100, 110, 120, 130, 140, 150];

export function GeneralPage() {
  const { t } = useTranslation(['settings', 'nav']);
  return (
    <>
      <SettingGroup title={t('general.appearance')}>
        <SelectRow
          setting="ui.language"
          label={t('general.language.label')}
          options={[
            { value: 'system', label: t('general.language.system') },
            ...languages.map((language) => ({ value: language.tag, label: language.name })),
            ...(import.meta.env.DEV ? [{ value: 'en-XA', label: t('general.language.pseudo') }] : []),
          ]}
        />
        <SelectRow
          setting="ui.theme"
          label={t('general.theme.label')}
          options={[
            { value: 'dark', label: t('general.theme.dark') },
            { value: 'light', label: t('general.theme.light') },
            { value: 'system', label: t('general.theme.system') },
          ]}
        />
        <SelectRow
          setting="ui.title_language"
          label={t('general.titles.label')}
          help={t('general.titles.help')}
          options={[
            { value: 'english', label: t('general.titles.english') },
            { value: 'romaji', label: t('general.titles.romaji') },
            { value: 'native', label: t('general.titles.native') },
          ]}
        />
        <SelectRow
          setting="ui.text_scale"
          label={t('general.text_size.label')}
          options={TEXT_SIZES.map((size) => ({ value: size, label: percent(size / 100) }))}
        />
        <SelectRow
          setting="ui.reduce_motion"
          label={t('general.motion.label')}
          options={[
            { value: 'system', label: t('general.motion.system') },
            { value: 'on', label: t('general.motion.on') },
            { value: 'off', label: t('general.motion.off') },
          ]}
        />
      </SettingGroup>

      <SettingGroup title={t('general.start_and_search')}>
        <SelectRow
          setting="ui.start_screen"
          label={t('general.start.label')}
          help={t('general.start.help')}
          options={[
            { value: 'home', label: t('nav:home') },
            { value: 'library', label: t('nav:library') },
            { value: 'discover', label: t('nav:discover') },
            { value: 'watchlist', label: t('nav:watchlist') },
          ]}
        />
        <SwitchRow setting="search.remember" label={t('general.remember.label')} help={t('general.remember.help')} />
      </SettingGroup>

      <HomeRows />

      <SettingGroup title={t('general.controller.title')}>
        <SelectRow
          setting="ui.controller_mode"
          label={t('general.controller.mode.label')}
          help={t('general.controller.mode.help')}
          options={[
            { value: 'auto', label: t('general.controller.auto') },
            { value: 'on', label: t('general.motion.on') },
            { value: 'off', label: t('general.motion.off') },
          ]}
        />
        <SelectRow
          setting="ui.controller_remote"
          label={t('general.controller.remote.label')}
          help={t('general.controller.remote.help')}
          options={[
            { value: 'auto', label: t('general.controller.remote.auto') },
            { value: 'on', label: t('general.motion.on') },
            { value: 'off', label: t('general.motion.off') },
          ]}
        />
        <SelectRow
          setting="ui.gamepad_glyphs"
          label={t('general.controller.glyphs.label')}
          help={t('general.controller.glyphs.help')}
          options={[
            { value: 'auto', label: t('general.controller.auto') },
            { value: 'xbox', label: t('general.controller.glyphs.xbox') },
            { value: 'playstation', label: t('general.controller.glyphs.playstation') },
            { value: 'nintendo', label: t('general.controller.glyphs.nintendo') },
            { value: 'steamdeck', label: t('general.controller.glyphs.steamdeck') },
          ]}
        />
      </SettingGroup>
    </>
  );
}
