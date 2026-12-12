import { LIST_VIEW_PATHS } from '@app/constants/list-views';
import { calendarPath } from '@app/features/calendar-view/calendar-url';

/** Constitor menu modules that map to Socius list views (ME-225). */
export const CONSTITOR_NAVIGATE_MODULES = [
  'tasks',
  'mail',
  'chat',
  'drive',
  'calendar',
  'companies',
  'home',
] as const;

export type ConstitorNavigateModule =
  (typeof CONSTITOR_NAVIGATE_MODULES)[number];

export type ConstitorNavigateMessage = {
  type: 'constitor:navigate';
  module: ConstitorNavigateModule;
  path?: string;
};

export function isConstitorNavigateModule(
  value: unknown
): value is ConstitorNavigateModule {
  return (
    typeof value === 'string' &&
    (CONSTITOR_NAVIGATE_MODULES as readonly string[]).includes(value)
  );
}

export function parseConstitorNavigateMessage(
  data: unknown,
  allowedOrigin: string,
  eventOrigin: string
): ConstitorNavigateMessage | null {
  if (eventOrigin !== allowedOrigin) return null;
  if (typeof data !== 'object' || data === null) return null;
  const record = data as Record<string, unknown>;
  if (record.type !== 'constitor:navigate') return null;
  if (!isConstitorNavigateModule(record.module)) return null;
  if (record.path !== undefined && typeof record.path !== 'string') return null;
  return {
    type: 'constitor:navigate',
    module: record.module,
    path: record.path,
  };
}

const MODULE_ROUTES: Record<ConstitorNavigateModule, string> = {
  home: LIST_VIEW_PATHS.home,
  mail: LIST_VIEW_PATHS.mail,
  chat: LIST_VIEW_PATHS.channels,
  drive: LIST_VIEW_PATHS.documents,
  calendar: calendarPath('timeGridWeek'),
  companies: LIST_VIEW_PATHS.companies,
  tasks: LIST_VIEW_PATHS.tasks,
};

/** Turn a shell-reported Socius path (`/app/tasks?…`) into a router path (`/tasks?…`). */
export function sociusPathToRouterPath(path: string): string {
  const trimmed = path.trim();
  if (!trimmed) return '/';
  if (trimmed.startsWith('/app')) {
    const rest = trimmed.slice('/app'.length);
    return rest.length > 0 ? rest : '/';
  }
  return trimmed.startsWith('/') ? trimmed : `/${trimmed}`;
}

/** Client-side destination for `constitor:navigate` (no full reload). */
export function constitorNavigateTarget(
  message: ConstitorNavigateMessage
): string {
  if (message.path) return sociusPathToRouterPath(message.path);
  return MODULE_ROUTES[message.module];
}
