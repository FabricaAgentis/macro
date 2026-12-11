import {
  reportTaskContext,
  startInBattalion,
  startInClaudeCode,
  startInCursor,
  startInOpenCode,
} from '@app/lib/constitor-shell';
import { copyBranchNameToClipboard } from '@core/util/branchName';
import { fireAndForget } from '@core/util/fireAndForget';
import CaretDown from '@icon/system/regular/caret-down.svg';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import { ButtonGroup, Dropdown } from '@ui';
import { createEffect, createSignal, For } from 'solid-js';
import { useMarkdownDocument } from '../context/markdown-document-context';
import { useDispatchAgentAction } from './DispatchAgentMenu';
import { useMarkdownName } from './MarkdownNameProvider';
import { taskMenuEntries } from './task-menu';

/**
 * P-14 (constituo issue 2179, T-1755): the task bar inside Constitor. The main button is
 * "Start in Battalion". The menu lists each IDE once: the shell starts Cursor, Claude Code
 * and OpenCode, and Codex and Zed open from here too. Copy branch name stays.
 * The shell hears the task as soon as the bar is shown, so those buttons can be used first.
 */
export function ConstitorTaskBar() {
  const [open, setOpen] = createSignal(false);
  const { documentId } = useMarkdownDocument();
  const { displayName } = useMarkdownName();
  const { platformActions, executeAction } = useDispatchAgentAction();
  const taskName = () => displayName() ?? '';
  const entries = () => taskMenuEntries(platformActions);

  createEffect(() => {
    reportTaskContext(documentId(), taskName());
  });

  return (
    <Dropdown open={open()} onOpenChange={setOpen}>
      <ButtonGroup
        finish="raised"
        variant="secondary"
        size="sm"
        class="border-0"
      >
        <ButtonGroup.Button
          data-testid="start-in-battalion"
          onClick={() => startInBattalion(documentId(), taskName())}
        >
          <span class="max-w-36 truncate">Start in Battalion</span>
        </ButtonGroup.Button>
        <ButtonGroup.Divider />
        <Dropdown.Trigger
          as={ButtonGroup.Button}
          aria-label="Task options"
          tooltip="Task options"
          variant="secondary"
          size="icon-sm"
        >
          <CaretDown class="size-3.5!" />
        </Dropdown.Trigger>
      </ButtonGroup>
      <Dropdown.Content>
        <Dropdown.Group>
          <For each={entries()}>
            {(entry) => (
              <Dropdown.Item
                data-testid={`start-in-${entry.id}`}
                onSelect={() => {
                  const id = documentId();
                  const name = taskName();
                  if (entry.id === 'cursor') startInCursor(id, name);
                  else if (entry.id === 'claude-code')
                    startInClaudeCode(id, name);
                  else if (entry.id === 'opencode') startInOpenCode(id, name);
                  else {
                    const action = platformActions.find(
                      (item) => item.key === entry.id
                    );
                    if (action)
                      fireAndForget(executeAction(action), 'dispatch-agent');
                  }
                }}
              >
                <span class="flex-1 truncate">{entry.label}</span>
              </Dropdown.Item>
            )}
          </For>
          <Dropdown.CopyItem
            icon={<GitBranchIcon class="size-4" />}
            onCopy={() =>
              copyBranchNameToClipboard(documentId(), { silent: true })
            }
          >
            <span class="flex-1 truncate">Copy branch name</span>
          </Dropdown.CopyItem>
        </Dropdown.Group>
      </Dropdown.Content>
    </Dropdown>
  );
}
