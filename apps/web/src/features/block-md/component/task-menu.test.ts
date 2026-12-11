import { expect, it } from 'vitest';
import { taskMenuEntries } from './task-menu';

const PLATFORM_ACTIONS = [
  { key: 'claude-code', name: 'Claude Code Web' },
  { key: 'codex-desktop', name: 'Codex Desktop' },
  { key: 'cursor', name: 'Cursor' },
  { key: 'zed', name: 'Zed' },
];

it('lists each IDE once in the task menu', () => {
  expect(taskMenuEntries(PLATFORM_ACTIONS).map((entry) => entry.label)).toEqual(
    [
      'Start in Cursor',
      'Start in Claude Code',
      'Start in OpenCode',
      'Start in Codex',
      'Start in Zed',
    ]
  );
});
