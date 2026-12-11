import { startInBattalion } from '@app/lib/constitor-shell';
import { copyBranchNameToClipboard } from '@core/util/branchName';
import { ButtonGroup, Dropdown } from '@ui';
import CaretDown from '@icon/system/regular/caret-down.svg';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import { createSignal } from 'solid-js';
import { useMarkdownName } from './MarkdownNameProvider';
import { useMarkdownDocument } from '../context/markdown-document-context';

/**
 * P-14 (constituo issue 2179): the task bar inside Constitor. One main button, "Start in Battalion", and a menu of
 * Constitor's own. It replaces the buttons of the supplier that open outside coding tools or hand out a token.
 */
export function ConstitorTaskBar() {
  const [open, setOpen] = createSignal(false);
  const { documentId } = useMarkdownDocument();
  const { displayName } = useMarkdownName();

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
          onClick={() => startInBattalion(documentId(), displayName() ?? '')}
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
