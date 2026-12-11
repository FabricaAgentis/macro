export type TaskMenuAction = { key: string; name: string };

export type TaskMenuEntry = { id: string; label: string };

/** Shell starts. The same IDE must not also appear under Open in. */
const SHELL_STARTS: TaskMenuEntry[] = [
  { id: 'cursor', label: 'Start in Cursor' },
  { id: 'claude-code', label: 'Start in Claude Code' },
  { id: 'opencode', label: 'Start in OpenCode' },
];

const SHELL_IDE = new Set(SHELL_STARTS.map((entry) => entry.id));

/** Platform-action keys that name an IDE the shell does not start. */
const DEEPLINK_LABEL: Record<string, string> = {
  'codex-desktop': 'Start in Codex',
  zed: 'Start in Zed',
};

function ideKey(actionKey: string): string {
  if (actionKey === 'claude-code') return 'claude-code';
  if (actionKey === 'codex-desktop') return 'codex';
  return actionKey;
}

/**
 * One row per IDE: Cursor, Claude Code, and OpenCode start in the shell.
 * Codex and Zed keep their Open in action, under the same "Start in" label,
 * and a shell IDE is not listed again.
 */
export function taskMenuEntries(actions: TaskMenuAction[]): TaskMenuEntry[] {
  const seen = new Set(SHELL_IDE);
  const rest: TaskMenuEntry[] = [];
  for (const action of actions) {
    const ide = ideKey(action.key);
    if (seen.has(ide)) continue;
    seen.add(ide);
    rest.push({
      id: action.key,
      label: DEEPLINK_LABEL[action.key] ?? action.name,
    });
  }
  return [...SHELL_STARTS, ...rest];
}
