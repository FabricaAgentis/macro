import { UserContextProvider, useIsAuthenticated } from '@core/context/user';
import { hasLoginCookie } from '@core/util/cookies';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { err, ok } from 'neverthrow';
import { Show } from 'solid-js';
import { afterAll, afterEach, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => {
  vi.stubGlobal('location', new URL('https://macro.constitor.ai/app/tasks'));
  return {
    fetch: vi.fn(),
    client: undefined as QueryClient | undefined,
  };
});
vi.mock('@service-auth/client', () => ({
  authServiceClient: { getLegacyUserPermissions: mocks.fetch },
}));
vi.mock('@core/auth/push-registration-lifecycle', () => ({
  syncPushRegistrations: vi.fn(),
}));
vi.mock('../client', () => ({
  get queryClient() {
    return mocks.client;
  },
  queryPersistence: { restoreQuery: vi.fn() },
}));

// The real gate, query, and auth context. A direct load of /app/tasks after
// the hosted OAuth callback has session cookies and no login hint.
import { useUserInfoQuery } from './user-info';

const SIGN_UP_GATE = 'Create an account to get started';

function TasksEntry() {
  const authenticated = useIsAuthenticated();
  const query = useUserInfoQuery();
  return (
    <Show
      when={authenticated() === true}
      fallback={
        <Show
          when={authenticated() === false && !query.isLoading}
          fallback={<span>Checking identity</span>}
        >
          <span>{SIGN_UP_GATE}</span>
        </Show>
      }
    >
      <span>Tasks</span>
    </Show>
  );
}

function mountTasksEntry() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  mocks.client = client;
  render(() => (
    <QueryClientProvider client={client}>
      <UserContextProvider>
        <TasksEntry />
      </UserContextProvider>
    </QueryClientProvider>
  ));
}

afterEach(() => {
  cleanup();
  mocks.client?.clear();
  vi.clearAllMocks();
});
afterAll(() => vi.unstubAllGlobals());

it('hydrates /app/tasks from the session cookie and skips the sign-up gate', async () => {
  expect(hasLoginCookie()).toBe(false);
  mocks.fetch.mockResolvedValue(
    ok({ id: 'viewer', userId: 'viewer', authenticated: true })
  );
  mountTasksEntry();

  expect(mocks.fetch).toHaveBeenCalledOnce();
  expect(await screen.findByText('Tasks')).toBeTruthy();
  expect(screen.queryByText(SIGN_UP_GATE)).toBeNull();
});

it('shows the sign-up gate when /app/tasks has no session', async () => {
  mocks.fetch.mockResolvedValue(err([{ code: 'UNAUTHORIZED' }]));
  mountTasksEntry();

  expect(await screen.findByText(SIGN_UP_GATE)).toBeTruthy();
  expect(screen.queryByText('Tasks')).toBeNull();
  expect(mocks.fetch).toHaveBeenCalledOnce();
});
