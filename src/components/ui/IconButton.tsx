// SPDX-License-Identifier: GPL-3.0-or-later
import { Button as BaseButton } from '@base-ui/react/button';
import type { ComponentProps, ReactNode } from 'react';
import { cn } from './cn';
import { Spinner } from './Spinner';
import { Tooltip } from './Tooltip';

const variants = {
  ghost: 'text-text-secondary hover:bg-surface-3 hover:text-text data-disabled:text-text-disabled',
  /** A disc that can lie on video or art. */
  'on-video': 'bg-video/40 text-on-video/90 hover:bg-video/60 data-disabled:text-on-video/50',
};

export type IconButtonProps = Omit<ComponentProps<typeof BaseButton>, 'className' | 'children'> & {
  /** The accessible name and the tooltip. */
  label: string;
  icon: ReactNode;
  variant?: keyof typeof variants;
  loading?: boolean;
  className?: string;
};

export function IconButton({
  label,
  icon,
  variant = 'ghost',
  loading,
  className,
  disabled,
  ...props
}: IconButtonProps) {
  return (
    <Tooltip label={label}>
      <BaseButton
        {...props}
        aria-label={label}
        disabled={disabled || loading}
        focusableWhenDisabled={loading}
        aria-busy={loading || undefined}
        className={cn(
          'inline-flex size-9 shrink-0 items-center justify-center rounded-md transition-[scale] duration-(--duration-fast) ease-standard active:scale-(--scale-press) controller:size-12',
          'data-disabled:pointer-events-none',
          variants[variant],
          className,
        )}
      >
        {loading ? <Spinner /> : icon}
      </BaseButton>
    </Tooltip>
  );
}
