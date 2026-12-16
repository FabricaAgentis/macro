import {
  reportTaskContext,
  startInClaudeCode,
  startInCursor,
  startInOpenCode,
} from '@app/lib/constitor-shell';
import { copyBranchNameToClipboard } from '@core/util/branchName';
import { fireAndForget } from '@core/util/fireAndForget';
import CaretDown from '@icon/system/regular/caret-down.svg';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import { useEntityProperties } from '@property/hooks';
import { useAgentAssignees } from '@property/queries/agent-assignees';
import { useBulkSaveEntityPropertiesMutation } from '@queries/properties/entity';
import { EntityType } from '@service-properties/generated/schemas/entityType';
import { ButtonGroup, Dropdown } from '@ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import { useMarkdownDocument } from '../context/markdown-document-context';
import { useTagsQuery } from '@queries/properties/tags';
import {
  advisedColleague,
  assigneeRefsWith,
  assigneesPropertyOf,
  battalionColleagues,
  isAssigned,
} from './battalion-start';
import { useDispatchAgentAction } from './DispatchAgentMenu';
import { useMarkdownName } from './MarkdownNameProvider';
import { taskMenuEntries } from './task-menu';

/**
 * P-14 (constituo issue 2179, T-1755): the task bar inside Constitor. The main button is
 * "Start in Battalion", which (P-24) assigns the task to an agent colleague with Socius's own
 * Assignees save, as the signed-in person; the bridge then runs the colleague. The menu lists each IDE once: the shell starts Cursor, Claude Code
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

  const agents = useAgentAssignees(() => true);
  const colleagues = createMemo(() => battalionColleagues(agents()));
  const { properties } = useEntityProperties(
    documentId(),
    EntityType.TASK,
    false
  );
  const save = useBulkSaveEntityPropertiesMutation();
  const assignTo = (colleagueId: string) => {
    const property = assigneesPropertyOf(properties());
    if (isAssigned(property, colleagueId)) return;
    fireAndForget(
      save.mutateAsync({
        properties: [
          {
            entityId: documentId(),
            entityType: EntityType.TASK,
            property,
            apiValues: {
              valueType: 'ENTITY',
              refs: assigneeRefsWith(property, colleagueId),
            },
          },
        ],
      }),
      'start-in-battalion-assign'
    );
  };
  // Constitor, 16 December 2026: the morning board update labels a task 'agent: <handle>'. The labels on this task,
  // as text, so the button can start the advised colleague in one click.
  const tags = useTagsQuery();
  const labelTexts = createMemo(() => {
    const texts = new Map<string, string>();
    for (const set of tags.data) {
      for (const option of set.options) {
        if (option.value.type === 'string') texts.set(option.id, option.value.value);
      }
    }
    return properties().flatMap((property) =>
      property.valueType === 'SELECT_STRING' && Array.isArray(property.value)
        ? property.value.flatMap((id) => texts.get(String(id)) ?? [])
        : []
    );
  });
  const advised = createMemo(() => advisedColleague(colleagues(), labelTexts()));

  // The advised colleague, or the only one: the button assigns. Otherwise the person picks from the menu.
  const startInBattalion = () => {
    const pick = advised();
    if (pick) return assignTo(pick.id);
    const [only, ...others] = colleagues();
    if (only && others.length === 0) assignTo(only.id);
    else setOpen(true);
  };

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
          disabled={colleagues().length === 0}
          tooltip={
            colleagues().length === 0
              ? 'No agent colleague to assign'
              : undefined
          }
          onClick={startInBattalion}
        >
          <span class="max-w-56 truncate">
            {advised()
              ? `Start in Battalion with ${advised()!.name}`
              : 'Start in Battalion'}
          </span>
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
      {/* The list fits the screen and scrolls: with many colleagues the last ones were out of reach. */}
      <Dropdown.Content class="max-h-[min(70vh,32rem)] overflow-y-auto">
        <Dropdown.Group>
          <Show when={colleagues().length > 1}>
            <For each={colleagues()}>
              {(colleague) => (
                <Dropdown.Item
                  data-testid="start-in-battalion-colleague"
                  onSelect={() => assignTo(colleague.id)}
                >
                  <span class="flex-1 truncate">
                    Start in Battalion with {colleague.name}
                  </span>
                </Dropdown.Item>
              )}
            </For>
          </Show>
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
