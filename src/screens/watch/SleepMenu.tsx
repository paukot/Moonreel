// SPDX-License-Identifier: GPL-3.0-or-later
import { Moon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { SleepTimer } from '../../api/bindings/SleepTimer';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { sendPlayer } from '../../features/player/play';
import { sleepCommand, useSleepChoices } from '../../features/player/sleep';

export function SleepMenu({ sleep }: { sleep: SleepTimer | null }) {
  const { t } = useTranslation('player');
  const { says, value, options } = useSleepChoices(sleep);
  return (
    <Menu
      trigger={
        says ? (
          <Button
            variant="ghost"
            icon={<Moon />}
            aria-label={t('sleep.is_on', { when: says })}
            className="text-on-video hover:bg-on-video/15"
          >
            {says}
          </Button>
        ) : (
          <IconButton variant="on-video" label={t('sleep.label')} icon={<Moon />} />
        )
      }
    >
      <MenuRadioGroup
        value={value}
        onValueChange={(next: string) => {
          const command = sleepCommand(next);
          if (command) void sendPlayer(command);
        }}
      >
        {options.map((option) => (
          <MenuRadioItem key={option.value} value={option.value}>
            {option.label}
          </MenuRadioItem>
        ))}
      </MenuRadioGroup>
    </Menu>
  );
}
