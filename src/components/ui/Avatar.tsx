// SPDX-License-Identifier: GPL-3.0-or-later
import { Avatar as BaseAvatar } from '@base-ui/react/avatar';
import { UserRound } from 'lucide-react';
import { cn } from './cn';

const sizes = {
  sm: 'size-6 text-caption',
  md: 'size-9 text-label controller:size-12',
  lg: 'size-20 text-title-lg',
};

/** The first letter as a reader sees it, which may be several code points. */
function initial(name: string): string | undefined {
  const [first] = new Intl.Segmenter().segment(name.trim());
  return first?.segment.toLocaleUpperCase();
}

/**
 * The picture of an account, or the first letter of its name until there is one. A screen
 * reader is told nothing: the name stands beside it, or names the button it is in.
 */
export function Avatar({
  name,
  image,
  size = 'md',
  className,
}: {
  /** Without one, as before a sign-in, it shows a figure. */
  name?: string;
  image?: string;
  size?: keyof typeof sizes;
  className?: string;
}) {
  return (
    <BaseAvatar.Root
      aria-hidden="true"
      className={cn(
        'inline-flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-surface-3 text-text-secondary select-none',
        sizes[size],
        className,
      )}
    >
      <BaseAvatar.Image src={image} alt="" className="size-full object-cover" />
      <BaseAvatar.Fallback>
        {initial(name ?? '') ?? <UserRound className={cn(size === 'sm' && 'size-4', size === 'lg' && 'size-10')} />}
      </BaseAvatar.Fallback>
    </BaseAvatar.Root>
  );
}
