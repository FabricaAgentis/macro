import {
  CONSTITOR_PARENT_ORIGIN,
  inConstitorShell,
} from '@app/lib/constitor-shell';
import {
  constitorNavigateTarget,
  parseConstitorNavigateMessage,
} from '@app/lib/constitor-shell-navigate';
import { ensureConstitorTaskWriteListener } from '@app/lib/constitor-shell-task-write';
import { useNavigate } from '@solidjs/router';
import { onMount } from 'solid-js';

/**
 * In the Constitor iframe: parent-driven navigation and task-write replies.
 * Mounted from app chrome; outside the shell this renders nothing.
 */
export function ConstitorShellBridge() {
  const navigate = useNavigate();

  onMount(() => {
    if (!inConstitorShell) return;
    ensureConstitorTaskWriteListener();
    const onMessage = (event: MessageEvent) => {
      const message = parseConstitorNavigateMessage(
        event.data,
        CONSTITOR_PARENT_ORIGIN,
        event.origin
      );
      if (!message) return;
      navigate(constitorNavigateTarget(message));
    };
    window.addEventListener('message', onMessage);
    return () => window.removeEventListener('message', onMessage);
  });

  return null;
}
