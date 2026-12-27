// SPDX-License-Identifier: GPL-3.0-or-later
import { Tabs as BaseTabs } from '@base-ui/react/tabs';
import type { ReactNode } from 'react';
import { cn } from './cn';
import { segment } from './segment';

const variants = {
  underline: {
    list: 'gap-x-1 border-b border-border',
    tab: '-mb-px border-b-2 border-transparent px-3 text-text-secondary hover:text-text data-active:border-accent data-active:text-text',
  },
  /** For filtering by a status. */
  pill: {
    list: 'gap-2',
    tab: 'rounded-full bg-surface-2 px-4 text-text-secondary hover:bg-surface-3 hover:text-text data-active:bg-selected data-active:text-text',
  },
  /** A switch between a few views of one page. */
  segment: {
    list: segment.track,
    tab: cn(
      segment.choice,
      'data-active:bg-accent-subtle data-active:text-accent data-active:inset-ring data-active:inset-ring-accent',
    ),
  },
};

/** Tabs for parts of one page. `children` are what the current one shows. */
export function Tabs({
  label,
  tabs,
  value,
  onChange,
  variant = 'underline',
  children,
}: {
  label: string;
  /** A tab has an `id` where something else has to find it. */
  tabs: readonly { value: string; label: ReactNode; id?: string }[];
  value: string;
  onChange: (value: string) => void;
  variant?: keyof typeof variants;
  children: ReactNode;
}) {
  return (
    <BaseTabs.Root value={value} onValueChange={(next) => onChange(next as string)} className="flex flex-col gap-2">
      <BaseTabs.List aria-label={label} className={cn('flex flex-wrap', variants[variant].list)}>
        {tabs.map((tab) => (
          <BaseTabs.Tab
            key={tab.value}
            id={tab.id}
            value={tab.value}
            className={cn('min-h-9 text-label select-none controller:min-h-12', variants[variant].tab)}
          >
            {tab.label}
          </BaseTabs.Tab>
        ))}
      </BaseTabs.List>
      <BaseTabs.Panel value={value}>{children}</BaseTabs.Panel>
    </BaseTabs.Root>
  );
}
