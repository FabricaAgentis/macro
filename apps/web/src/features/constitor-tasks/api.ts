/**
 * constitor P-8 (constituo #1331): Socius reads and writes the tenant's Company OS
 * tasks through the Constitor platform API, with the session it already has.
 *
 * - The platform origin is fixed here; there is no new environment variable.
 * - `credentials: 'include'` sends the existing Constitor session cookie.
 * - Every write carries the CSRF header the platform requires from Socius.
 * - The tenant is never sent: the platform takes it from the session.
 * - Ticking Completed asks for review (`in_review`) only; nothing here sets done.
 */
export const CONSTITOR_API_ORIGIN = 'https://app.constitor.ai';
export const CONSTITOR_CSRF_HEADER = 'x-constitor-csrf';
export const CONSTITOR_CSRF_VALUE = 'socius';

export type ConstitorTask = {
  id: string;
  title: string;
  status: string;
  number: number | null;
  /** `T-12`: the platform's own label, so it is not read as a GitHub #number. */
  label: string | null;
  /** The executor Company OS recorded; the Completed tick runs the workflow `manual-completion`. */
  executor: string | null;
};

type BoardTask = {
  id?: unknown;
  title?: unknown;
  status?: unknown;
  company_os_number?: unknown;
  company_os_label?: unknown;
  company_os_executor_id?: unknown;
};

export function toConstitorTask(raw: unknown): ConstitorTask | null {
  if (!raw || typeof raw !== 'object') return null;
  const row = raw as BoardTask;
  if (typeof row.id !== 'string' || typeof row.title !== 'string') return null;
  const number =
    typeof row.company_os_number === 'number' &&
    Number.isInteger(row.company_os_number) &&
    row.company_os_number > 0
      ? row.company_os_number
      : null;
  return {
    id: row.id,
    title: row.title,
    status: typeof row.status === 'string' ? row.status : '',
    number,
    label:
      typeof row.company_os_label === 'string' && row.company_os_label
        ? row.company_os_label
        : number === null
          ? null
          : `T-${number}`,
    executor:
      typeof row.company_os_executor_id === 'string' &&
      row.company_os_executor_id
        ? row.company_os_executor_id
        : null,
  };
}

/** `T-12`, or an empty string when Company OS has not numbered the task. */
export function taskNumberLabel(task: Pick<ConstitorTask, 'number'>): string {
  return task.number === null ? '' : `T-${task.number}`;
}

export const MANUAL_COMPLETION = 'manual-completion';

/**
 * Completed in Socius means "done by me, please review": in review, done or cancelled, or the manual-completion
 * workflow is still running for the tick (Company OS moves the task to review when that run completes).
 */
export function isTicked(
  task: Pick<ConstitorTask, 'status'> & { executor?: string | null }
): boolean {
  return (
    (task.status === 'in_progress' && task.executor === MANUAL_COMPLETION) ||
    task.status === 'in_review' ||
    task.status === 'done' ||
    task.status === 'cancelled'
  );
}

export class ConstitorApiError extends Error {
  constructor(
    readonly status: number,
    message: string
  ) {
    super(message);
  }
}

type Fetch = typeof fetch;

async function call(
  path: string,
  init: RequestInit,
  fetchImpl: Fetch
): Promise<unknown> {
  const write = (init.method ?? 'GET') !== 'GET';
  const headers: Record<string, string> = { accept: 'application/json' };
  if (write) {
    headers['content-type'] = 'application/json';
    headers[CONSTITOR_CSRF_HEADER] = CONSTITOR_CSRF_VALUE;
  }
  const response = await fetchImpl(`${CONSTITOR_API_ORIGIN}${path}`, {
    ...init,
    headers,
    credentials: 'include',
    mode: 'cors',
  });
  const body: unknown = await response.json().catch(() => null);
  if (!response.ok) {
    const error =
      body && typeof body === 'object' && 'error' in body
        ? String((body as { error: unknown }).error)
        : `HTTP ${response.status}`;
    throw new ConstitorApiError(response.status, error);
  }
  return body;
}

export async function listTasks(
  fetchImpl: Fetch = fetch
): Promise<ConstitorTask[]> {
  const body = await call(
    '/api/v1/company/tasks',
    { method: 'GET' },
    fetchImpl
  );
  const items =
    body &&
    typeof body === 'object' &&
    Array.isArray((body as { items?: unknown }).items)
      ? (body as { items: unknown[] }).items
      : [];
  return items
    .map(toConstitorTask)
    .filter((task): task is ConstitorTask => task !== null);
}

/** A new task in the tenant's default Product (no product_id is sent), in Backlog. */
export async function createTask(
  title: string,
  fetchImpl: Fetch = fetch
): Promise<ConstitorTask | null> {
  const body = await call(
    '/api/v1/company/tasks',
    {
      method: 'POST',
      body: JSON.stringify({ title: title.trim(), status: 'backlog' }),
    },
    fetchImpl
  );
  return toConstitorTask((body as { task?: unknown } | null)?.task);
}

/** Tick Completed: ask for review. The target is fixed by the platform; no body is needed. */
export async function tickCompleted(
  id: string,
  fetchImpl: Fetch = fetch
): Promise<ConstitorTask | null> {
  const body = await call(
    `/api/v1/company/tasks/${encodeURIComponent(id)}/review`,
    { method: 'POST', body: '{}' },
    fetchImpl
  );
  return toConstitorTask((body as { task?: unknown } | null)?.task);
}
