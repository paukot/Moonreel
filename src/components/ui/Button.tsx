// SPDX-License-Identifier: GPL-3.0-or-later
import { Button as BaseButton } from '@base-ui/react/button';
import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps, ReactNode } from 'react';
import { cn } from './cn';
import { Spinner } from './Spinner';

const button = cva(
  'relative inline-flex max-w-full shrink-0 items-center justify-center gap-2 rounded-md py-1.5 text-center text-label wrap-anywhere select-none transition-[scale] duration-(--duration-fast) ease-standard active:scale-(--scale-press) data-disabled:pointer-events-none',
  {
    variants: {
      variant: {
        primary: 'bg-accent text-on-accent hover:bg-accent-hover active:bg-accent-pressed',
        secondary: 'bg-surface-3 text-text hover:bg-selected',
        ghost: 'text-text-secondary hover:bg-surface-3 hover:text-text',
        danger: 'bg-danger text-on-danger hover:opacity-90 active:opacity-80',
      },
      size: {
        md: 'min-h-9 px-4 controller:min-h-12',
        lg: 'min-h-12 px-6 text-body-lg',
      },
    },
    compoundVariants: [{ variant: 'ghost', size: 'md', className: 'px-3' }],
    defaultVariants: { variant: 'secondary', size: 'md' },
  },
);

export type ButtonProps = Omit<ComponentProps<typeof BaseButton>, 'className'> &
  VariantProps<typeof button> & {
    /** Keeps the width and shows a spinner in place of the label. */
    loading?: boolean;
    /** Leads the label. */
    icon?: ReactNode;
    className?: string;
  };

export function Button({
  variant,
  size,
  loading,
  icon,
  className,
  disabled,
  focusableWhenDisabled,
  children,
  ...props
}: ButtonProps) {
  return (
    <BaseButton
      {...props}
      disabled={disabled || loading}
      // Loading must not throw the focus off the button that was just pressed.
      focusableWhenDisabled={loading || focusableWhenDisabled}
      aria-busy={loading || undefined}
      className={cn(
        button({ variant, size }),
        !loading && 'data-disabled:text-text-disabled',
        !loading && variant !== 'ghost' && 'data-disabled:bg-surface-3',
        className,
      )}
    >
      {/* Transparent, not hidden: the label stays the button's name. */}
      <span className={cn('inline-flex items-center gap-2', loading && 'opacity-0')}>
        {icon}
        {children}
      </span>
      {loading && <Spinner className="absolute" />}
    </BaseButton>
  );
}
