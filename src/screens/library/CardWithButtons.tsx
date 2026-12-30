// SPDX-License-Identifier: GPL-3.0-or-later
import { Ellipsis } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { IconButton } from '../../components/ui/IconButton';
import { Menu } from '../../components/ui/Menu';

/** A poster card with what is most often done with it as a button below, and the rest in a menu beside that. */
export function CardWithButtons({
  name,
  card,
  button,
  menu,
  children,
}: {
  name: string;
  card: ReactNode;
  button: ReactNode;
  menu: ReactNode;
  /** Said between the card and the buttons. */
  children?: ReactNode;
}) {
  const { t } = useTranslation('local');
  return (
    <div className="flex h-full flex-col gap-2">
      {card}
      {/* The buttons of a row stand on one line, however much is said above them. */}
      <div className="mt-auto flex flex-col gap-2 px-1 pb-2">
        {children}
        <div className="flex items-center gap-1">
          {button}
          <Menu trigger={<IconButton label={t('menu_of', { title: name })} icon={<Ellipsis />} />}>{menu}</Menu>
        </div>
      </div>
    </div>
  );
}

/** Of the button, which takes the room the menu leaves. */
export const CARD_BUTTON = 'min-w-0 flex-1 px-2';
