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
import { Dynamic } from 'solid-js/web';
import { useMarkdownDocument } from '../context/markdown-document-context';
import { useDispatchAgentAction } from './DispatchAgentMenu';
import { useMarkdownName } from './MarkdownNameProvider';

/**
 * P-14 (constituo issue 2179, T-1755): the task bar inside Constitor. The main button is
 * "Start in Battalion". The menu asks the shell to start the same task in Cursor, Claude Code
 * or OpenCode, and still offers the app's own Open in actions and Copy branch name.
 * The shell hears the task as soon as the bar is shown, so those buttons can be used first.
 */
export function ConstitorTaskBar() {
  const [open, setOpen] = createSignal(false);
  const { documentId } = useMarkdownDocument();
  const { displayName } = useMarkdownName();
  const { platformActions, executeAction } = useDispatchAgentAction();
  const taskName = () => displayName() ?? '';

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
          <Dropdown.Item
            data-testid="start-in-cursor"
            onSelect={() => startInCursor(documentId(), taskName())}
          >
            <span class="flex-1 truncate">Start in Cursor</span>
          </Dropdown.Item>
          <Dropdown.Item
            data-testid="start-in-claude-code"
            onSelect={() => startInClaudeCode(documentId(), taskName())}
          >
            <span class="flex-1 truncate">Start in Claude Code</span>
          </Dropdown.Item>
          <Dropdown.Item
            data-testid="start-in-opencode"
            onSelect={() => startInOpenCode(documentId(), taskName())}
          >
            <span class="flex-1 truncate">Start in OpenCode</span>
          </Dropdown.Item>
          <Dropdown.CopyItem
            icon={<GitBranchIcon class="size-4" />}
            onCopy={() =>
              copyBranchNameToClipboard(documentId(), { silent: true })
            }
          >
            <span class="flex-1 truncate">Copy branch name</span>
          </Dropdown.CopyItem>
        </Dropdown.Group>
        <Dropdown.Group>
          <Dropdown.GroupLabel>Open in</Dropdown.GroupLabel>
          <For each={platformActions}>
            {(action) => (
              <Dropdown.Item
                onSelect={() => {
                  fireAndForget(executeAction(action), 'dispatch-agent');
                }}
              >
                <Dynamic component={action.icon} class="size-4 shrink-0" />
                <span class="flex-1 truncate">{action.name}</span>
              </Dropdown.Item>
            )}
          </For>
        </Dropdown.Group>
      </Dropdown.Content>
    </Dropdown>
  );
}
