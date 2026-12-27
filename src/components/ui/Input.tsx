// SPDX-License-Identifier: GPL-3.0-or-later
import { Field } from '@base-ui/react/field';
import { Input as BaseInput } from '@base-ui/react/input';
import { CircleAlert } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';
import { cn } from './cn';

export type InputProps = Omit<ComponentProps<typeof BaseInput>, 'className'> & {
  label: string;
  /** For a field whose purpose is plain from its place, such as the search field. */
  hideLabel?: boolean;
  /** Says what is wrong and what to do. Its presence marks the field invalid. */
  error?: string;
  icon?: ReactNode;
  /** Makes it a box of so many lines, for text of more than one. */
  lines?: number;
  /** What the field wants, said below it. */
  hint?: string;
  className?: string;
};

export function Input({ label, hideLabel, error, icon, lines, hint, className, disabled, ...props }: InputProps) {
  return (
    <Field.Root invalid={error !== undefined} disabled={disabled} className={cn('flex flex-col gap-1', className)}>
      <Field.Label className={cn('text-label text-text-secondary', hideLabel && 'sr-only')}>{label}</Field.Label>
      <span className="relative flex items-center text-text-muted">
        {icon && <span className="pointer-events-none absolute start-3 flex">{icon}</span>}
        <BaseInput
          {...props}
          render={lines ? <textarea rows={lines} /> : undefined}
          className={cn(
            'w-full border border-control-border bg-surface-1 text-body text-text placeholder:text-text-muted',
            lines ? 'resize-y rounded-lg px-3 py-2' : 'h-9 rounded-full px-4 controller:h-12',
            'hover:border-text-muted data-disabled:border-border data-disabled:text-text-disabled',
            'aria-invalid:border-danger data-invalid:border-danger',
            icon && 'ps-10',
          )}
        />
      </span>
      {hint && <Field.Description className="text-caption text-text-muted">{hint}</Field.Description>}
      <Field.Error
        match={error !== undefined}
        role="alert"
        className="flex items-center gap-1 text-caption wrap-anywhere text-danger"
      >
        <CircleAlert className="size-4" />
        {error}
      </Field.Error>
    </Field.Root>
  );
}
