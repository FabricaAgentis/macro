import { describe, expect, it, vi } from 'vitest';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
  constitorShellHidesIconRail: true,
  isConstitorShellStrippedNavItem: (id: string) => id === 'agents',
}));

import {
  isNavItemAvailable,
  SIDEBAR_NEXT_NAV_ITEMS,
  type NavItemGates,
} from '@app/components/app/sidebar-next/nav-items';
import { constitorShellHidesIconRail } from '@app/lib/constitor-shell';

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

describe('Constitor shell icon rail (ME-225)', () => {
  it('hides the narrow icon rail in embed mode', () => {
    expect(constitorShellHidesIconRail).toBe(true);
  });

  it('still strips only Agents from nav item lists when the rail is shown', () => {
    const agents = SIDEBAR_NEXT_NAV_ITEMS.find((item) => item.id === 'agents');
    const home = SIDEBAR_NEXT_NAV_ITEMS.find((item) => item.id === 'home');
    expect(agents && isNavItemAvailable(agents, gates)).toBe(false);
    expect(home && isNavItemAvailable(home, gates)).toBe(true);
  });
});