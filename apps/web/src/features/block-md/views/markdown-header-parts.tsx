import { AskMacroButton } from '@app/features/chat/ChatWithAgentButton';
import { inConstitorShell } from '@app/lib/constitor-shell';
import { TaskTimerButton } from '@app/features/time-tracking/task-timer-button';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import { SidePanel } from '@components/app/side-panel';
import { Show } from 'solid-js';
import { ConstitorTaskBar } from '../component/ConstitorTaskBar';
import { DispatchAgentButton } from '../component/DispatchAgentMenu';
import { useMarkdownName } from '../component/MarkdownNameProvider';
import { useMarkdownDocument } from '../context/markdown-document-context';

/**
 * Dispatch Agent and Start timer, on a task, and Ask Macro, shown before Share
 * in a desktop document header.
 */
export function MarkdownHeaderActions() {
  const { documentId, kind, permissions } = useMarkdownDocument();
  const { displayName } = useMarkdownName();

  return (
    <SidePanel.HeaderActions>
      <div class="flex shrink-0 items-center gap-1">
        <Show when={kind() === 'task'}>
          <Show
            when={!inConstitorShell}
            fallback={<ConstitorTaskBar />}
          >
            <DispatchAgentButton showPrimaryLabel />
          </Show>
          <Show when={permissions.canEdit()}>
            <TaskTimerButton taskId={documentId()} />
          </Show>
        </Show>
        <HeaderActionGroup label="Actions">
          <Show when={!inConstitorShell}>
            <AskMacroButton
              grouped
              entity={{
                type: 'document',
                id: documentId(),
                name: displayName() ?? '',
                fileType: 'md',
              }}
            />
          </Show>
        </HeaderActionGroup>
      </div>
    </SidePanel.HeaderActions>
  );
}
