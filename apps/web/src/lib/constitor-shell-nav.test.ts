import { describe, expect, it, vi } from 'vitest';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
  isConstitorShellStrippedNavItem: (id: string) => id === 'agents',
}));

import {
  isNavItemAvailable,
  SIDEBAR_NEXT_NAV_ITEMS,
  type NavItemGates,
} from '@app/components/app/sidebar-next/nav-items';
import { isConstitorShellStrippedNavItem } from '@app/lib/constitor-shell';

const gates: NavItemGates = {
  showNotifications: true,
  showForYou: true,
  showCustomers: true,
  showCalls: true,
  showReviews: true,
  showActivity: true,
  showExternal: true,
  showPasswords: true,
  prefs: { order: [], hidden: new Set() },
};

describe('Constitor shell rail', () => {
  it('strips only Agents from the rail', () => {
    expect(isConstitorShellStrippedNavItem('agents')).toBe(true);
    expect(isConstitorShellStrippedNavItem('home')).toBe(false);
    expect(isConstitorShellStrippedNavItem('for-you')).toBe(false);

    const agents = SIDEBAR_NEXT_NAV_ITEMS.find((item) => item.id === 'agents');
    const home = SIDEBAR_NEXT_NAV_ITEMS.find((item) => item.id === 'home');
    expect(agents && isNavItemAvailable(agents, gates)).toBe(false);
    expect(home && isNavItemAvailable(home, gates)).toBe(true);
  });
});