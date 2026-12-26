// SPDX-License-Identifier: GPL-3.0-or-later
import { Tabs as BaseTabs } from '@base-ui/react/tabs';
import type { ReactNode } from 'react';

/** Underlined tabs for parts of one page. `children` are what the current one shows. */
export function Tabs({
  label,
  tabs,
  value,
  onChange,
  children,
}: {
  label: string;
  tabs: readonly { value: string; label: string }[];
  value: string;
  onChange: (value: string) => void;
  children: ReactNode;
}) {
  return (
    <BaseTabs.Root value={value} onValueChange={(next) => onChange(next as string)} className="flex flex-col gap-2">
      <BaseTabs.List aria-label={label} className="flex flex-wrap gap-x-1 border-b border-border">
        {tabs.map((tab) => (
          <BaseTabs.Tab
            key={tab.value}
            value={tab.value}
            className="-mb-px min-h-9 border-b-2 border-transparent px-3 text-label text-text-secondary select-none hover:text-text data-active:border-accent data-active:text-text controller:min-h-12"
          >
            {tab.label}
          </BaseTabs.Tab>
        ))}
      </BaseTabs.List>
      <BaseTabs.Panel value={value}>{children}</BaseTabs.Panel>
    </BaseTabs.Root>
  );
}
