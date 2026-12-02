import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, describe, expect, it } from 'vitest';
import {
  CONSTITOR_API_ORIGIN,
  CONSTITOR_CSRF_HEADER,
  CONSTITOR_CSRF_VALUE,
  isTicked,
  taskNumberLabel,
  toConstitorTask,
} from './api';
import { ConstitorTasksView } from './constitor-tasks-view';

type Sent = { url: string; init: RequestInit };

function fakeApi(rows: Record<string, unknown>[]) {
  const sent: Sent[] = [];
  const fetchImpl = (async (url: string, init: RequestInit) => {
    sent.push({ url, init });
    const method = init.method ?? 'GET';
    if (method === 'GET') return Response.json({ items: rows });
    if (url.endsWith('/review')) {
      const id = decodeURIComponent(url.split('/').at(-2) ?? '');
      const row = rows.find((item) => item.id === id);
      return Response.json({ task: { ...row, status: 'in_review' } });
    }
    const body = JSON.parse(String(init.body));
    const created = {
      id: `t-${rows.length + 1}`,
      title: body.title,
      status: 'backlog',
      company_os_number: rows.length + 1,
    };
    rows.push(created);
    return Response.json({ task: created }, { status: 201 });
  }) as unknown as typeof fetch;
  return { sent, fetchImpl };
}

afterEach(cleanup);

describe('constitor P-8 tasks', () => {
  it('maps the number and the Completed tick', () => {
    expect(
      toConstitorTask({
        id: 'a',
        title: 'A',
        status: 'backlog',
        company_os_number: 3,
      })
    ).toEqual({
      id: 'a',
      title: 'A',
      status: 'backlog',
      number: 3,
      label: 'T-3',
      executor: null,
    });
    expect(taskNumberLabel({ number: 3 })).toBe('T-3');
    expect(taskNumberLabel({ number: null })).toBe('');
    expect(isTicked({ status: 'in_review' })).toBe(true);
    expect(isTicked({ status: 'backlog' })).toBe(false);
    // The tick's own workflow is still running: ticked. Agent work in progress is not.
    expect(
      isTicked({ status: 'in_progress', executor: 'manual-completion' })
    ).toBe(true);
    expect(isTicked({ status: 'in_progress', executor: 'porta' })).toBe(false);
  });

  it('lists, adds and ticks with the session cookie, CSRF on writes and no tenant', async () => {
    const { sent, fetchImpl } = fakeApi([
      {
        id: 't-1',
        title: 'Call the supplier back',
        status: 'backlog',
        company_os_number: 1,
      },
    ]);
    render(() => <ConstitorTasksView fetchImpl={fetchImpl} />);
    await screen.findByText('T-1');
    expect(screen.getByText('Call the supplier back')).toBeTruthy();

    fireEvent.input(screen.getByLabelText('New task'), {
      target: { value: 'Send the quote' },
    });
    fireEvent.click(screen.getByText('Add'));
    await screen.findByText('T-2');

    fireEvent.click(screen.getByLabelText('Completed: Call the supplier back'));
    await waitFor(() =>
      expect(
        (
          screen.getByLabelText(
            'Completed: Call the supplier back'
          ) as HTMLInputElement
        ).checked
      ).toBe(true)
    );

    for (const { url, init } of sent) {
      expect(
        url.startsWith(`${CONSTITOR_API_ORIGIN}/api/v1/company/tasks`)
      ).toBe(true);
      expect(init.credentials).toBe('include');
      const headers = init.headers as Record<string, string>;
      const write = (init.method ?? 'GET') !== 'GET';
      expect(headers[CONSTITOR_CSRF_HEADER] === CONSTITOR_CSRF_VALUE).toBe(
        write
      );
      expect(url.includes('tenant') || url.includes('organisation')).toBe(
        false
      );
      if (init.body) {
        const body = JSON.parse(String(init.body));
        expect(
          'tenant_id' in body ||
            'organisation_id' in body ||
            'product_id' in body
        ).toBe(false);
        expect(
          'target' in body || 'status' in body ? body.status !== 'done' : true
        ).toBe(true);
      }
    }
    const tick = sent.find(({ url }) => url.endsWith('/review'));
    expect(tick?.url).toBe(
      `${CONSTITOR_API_ORIGIN}/api/v1/company/tasks/t-1/review`
    );
  });

  it('shows the platform reason when a task cannot go to review and leaves it unticked', async () => {
    const reason =
      'This Task has not been run yet, so Company OS cannot move it to review.';
    const fetchImpl = (async (_url: string, init: RequestInit) =>
      (init.method ?? 'GET') === 'GET'
        ? Response.json({
            items: [
              {
                id: 't-1',
                title: 'Never run',
                status: 'backlog',
                company_os_label: 'T-4',
              },
            ],
          })
        : Response.json(
            { error: reason },
            { status: 409 }
          )) as unknown as typeof fetch;
    render(() => <ConstitorTasksView fetchImpl={fetchImpl} />);
    await screen.findByText('T-4');
    fireEvent.click(screen.getByLabelText('Completed: Never run'));
    expect((await screen.findByRole('alert')).textContent).toBe(reason);
    expect(
      (screen.getByLabelText('Completed: Never run') as HTMLInputElement)
        .checked
    ).toBe(false);
  });
});
