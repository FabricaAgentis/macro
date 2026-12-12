import { describe, expect, it } from 'vitest';
import {
  constitorNavigateTarget,
  parseConstitorNavigateMessage,
  sociusPathToRouterPath,
} from './constitor-shell-navigate';

const ORIGIN = 'https://app.constitor.ai';

describe('constitor:navigate', () => {
  it('rejects wrong origins', () => {
    expect(
      parseConstitorNavigateMessage(
        { type: 'constitor:navigate', module: 'tasks' },
        ORIGIN,
        'https://evil.example'
      )
    ).toBeNull();
  });

  it('maps modules to native list routes', () => {
    expect(
      constitorNavigateTarget({
        type: 'constitor:navigate',
        module: 'drive',
      })
    ).toBe('/documents');
    expect(
      constitorNavigateTarget({
        type: 'constitor:navigate',
        module: 'chat',
      })
    ).toBe('/channels');
  });

  it('honours an explicit Socius path from the shell', () => {
    const message = parseConstitorNavigateMessage(
      {
        type: 'constitor:navigate',
        module: 'tasks',
        path: '/app/tasks?s0.tasks.tab=team-tasks',
      },
      ORIGIN,
      ORIGIN
    );
    expect(message).not.toBeNull();
    expect(constitorNavigateTarget(message!)).toBe(
      '/tasks?s0.tasks.tab=team-tasks'
    );
    expect(sociusPathToRouterPath('/app/mail')).toBe('/mail');
  });
});