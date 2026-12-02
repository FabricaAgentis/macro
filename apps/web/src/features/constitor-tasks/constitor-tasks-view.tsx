/**
 * constitor P-8 (constituo #1331): the task list in the Socius shell shows the
 * tenant's Company OS tasks instead of Macro's own task list. Functional only:
 * list, add, tick Completed (asks for review) and the T-number.
 */
import { createResource, createSignal, For, Show } from 'solid-js';
import {
  type ConstitorTask,
  createTask,
  isTicked,
  listTasks,
  taskNumberLabel,
  tickCompleted,
} from './api';

export function ConstitorTasksView(props: { fetchImpl?: typeof fetch }) {
  const fetchImpl = () => props.fetchImpl ?? fetch;
  const [tasks, { refetch, mutate }] = createResource(() =>
    listTasks(fetchImpl())
  );
  const [title, setTitle] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');

  const run = async (work: () => Promise<void>): Promise<boolean> => {
    setBusy(true);
    setError('');
    try {
      await work();
      return true;
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const add = (event: Event) => {
    event.preventDefault();
    const text = title().trim();
    if (!text) return;
    void run(async () => {
      await createTask(text, fetchImpl());
      setTitle('');
      await refetch();
    });
  };

  const tick = async (task: ConstitorTask, box: HTMLInputElement) => {
    const ok = await run(async () => {
      const next = await tickCompleted(task.id, fetchImpl());
      mutate((rows) =>
        (rows ?? []).map((row) =>
          row.id === task.id ? (next ?? { ...row, status: 'in_review' }) : row
        )
      );
    });
    // A refused tick (for example a task that was never run) leaves the box unticked.
    if (!ok) box.checked = false;
  };

  return (
    <section aria-label="Tasks" class="flex flex-col gap-3 p-4">
      <form onSubmit={add} class="flex gap-2">
        <input
          aria-label="New task"
          class="flex-1 border px-2 py-1"
          value={title()}
          onInput={(event) => setTitle(event.currentTarget.value)}
        />
        <button type="submit" disabled={busy() || !title().trim()}>
          Add
        </button>
      </form>
      <Show when={error()}>
        <p role="alert">{error()}</p>
      </Show>
      <Show when={tasks.error}>
        <p role="alert">The tasks could not be loaded.</p>
      </Show>
      <Show when={!tasks.loading} fallback={<p>Loading…</p>}>
        <ul class="flex flex-col gap-1">
          <For each={tasks() ?? []}>
            {(task) => (
              <li class="flex items-center gap-2">
                <input
                  type="checkbox"
                  aria-label={`Completed: ${task.title}`}
                  checked={isTicked(task)}
                  disabled={busy() || isTicked(task)}
                  onChange={(event) => void tick(task, event.currentTarget)}
                />
                <span class="tabular-nums">
                  {task.label ?? taskNumberLabel(task)}
                </span>
                <span>{task.title}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}
