// SPDX-License-Identifier: GPL-3.0-or-later
import { Heart } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { FavouriteKind } from '../../api/bindings/FavouriteKind';
import { cn } from '../../components/ui/cn';
import { IconButton, type IconButtonProps } from '../../components/ui/IconButton';
import { useFavourite } from './anilist';

/** The heart of a show, a studio or somebody. There is none without an AniList account. */
export function FavouriteButton({
  kind,
  id,
  variant,
}: {
  kind: FavouriteKind;
  id: number;
  variant?: IconButtonProps['variant'];
}) {
  const { t } = useTranslation('show');
  const favourite = useFavourite(kind, id);
  if (!favourite) return null;
  return (
    <IconButton
      label={t('favourite')}
      aria-pressed={favourite.on}
      icon={<Heart className={cn(favourite.on && 'fill-current')} />}
      variant={variant}
      className={cn(favourite.on && variant !== 'on-video' && 'text-accent hover:text-accent')}
      onClick={favourite.turn}
    />
  );
}
