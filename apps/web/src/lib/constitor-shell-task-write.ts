import {
  CONSTITOR_PARENT_ORIGIN,
  inConstitorShell,
} from '@app/lib/constitor-shell';
import { SYSTEM_PROPERTY_IDS } from '@property/constants';
import type {
  Property,
  PropertyApiValues,
  PropertyDefinitionDomain,
} from '@property/types';
import { isInstantiatedProperty } from '@property/utils/typeGuards';
import type { BulkSaveEntityPropertiesInput } from '@queries/properties/graphql/entity';
import type { PropertyInput } from '@service-storage/generated/schemas/propertyInput';

export type ConstitorTaskWriteAction = 'create' | 'status' | 'move' | 'update';

export type ConstitorTaskWriteResult = {
  ok: boolean;
  task?: unknown;
  error?: string;
  passthrough?: boolean;
};

type Pending = {
  resolve: (result: ConstitorTaskWriteResult) => void;
  reject: (error: Error) => void;
  timeoutId: ReturnType<typeof setTimeout>;
};

const pending = new Map<string, Pending>();

let listenerInstalled = false;

function isTaskWriteResult(data: unknown): data is {
  type: 'constitor:task-write-result';
  requestId: string;
  ok: boolean;
  task?: unknown;
  error?: string;
  passthrough?: boolean;
} {
  if (typeof data !== 'object' || data === null) return false;
  const record = data as Record<string, unknown>;
  return (
    record.type === 'constitor:task-write-result' &&
    typeof record.requestId === 'string' &&
    typeof record.ok === 'boolean'
  );
}

export function ensureConstitorTaskWriteListener(): void {
  if (listenerInstalled || !inConstitorShell || typeof window === 'undefined') {
    return;
  }
  listenerInstalled = true;
  window.addEventListener('message', (event: MessageEvent) => {
    if (event.origin !== CONSTITOR_PARENT_ORIGIN) return;
    if (!isTaskWriteResult(event.data)) return;
    const entry = pending.get(event.data.requestId);
    if (!entry) return;
    clearTimeout(entry.timeoutId);
    pending.delete(event.data.requestId);
    entry.resolve({
      ok: event.data.ok,
      task: event.data.task,
      error:
        typeof event.data.error === 'string' ? event.data.error : undefined,
      passthrough: event.data.passthrough === true ? true : undefined,
    });
  });
}

export function requestConstitorTaskWrite(
  action: ConstitorTaskWriteAction,
  payload: Record<string, unknown>
): Promise<ConstitorTaskWriteResult> {
  ensureConstitorTaskWriteListener();
  if (!inConstitorShell || typeof window === 'undefined') {
    return Promise.resolve({ ok: true });
  }
  const requestId = crypto.randomUUID();
  return new Promise((resolve, reject) => {
    const timeoutId = setTimeout(() => {
      pending.delete(requestId);
      reject(new Error('Constitor task write timed out'));
    }, 30_000);
    pending.set(requestId, { resolve, reject, timeoutId });
    window.parent.postMessage(
      { type: 'constitor:task-write', requestId, action, payload },
      CONSTITOR_PARENT_ORIGIN
    );
  });
}

type ConstitorShellTaskCreateArgs = {
  title?: string;
  content?: string;
  projectId?: string;
  propertyValues?: PropertyInput[];
  shareWithTeam?: boolean;
  pinnedPropertyDefinitionIds?: string[];
};

/** Notify the Constitor shell before a native task create (Option B2, ME-223). */
export async function constitorShellNotifyTaskCreate(
  args?: ConstitorShellTaskCreateArgs
): Promise<ConstitorTaskWriteResult> {
  return requestConstitorTaskWrite('create', {
    title: args?.title ?? '',
    description: args?.content ?? '',
    project_id: args?.projectId,
    propertyValues: args?.propertyValues,
  });
}

function propertyDefinitionId(
  property: Property | PropertyDefinitionDomain
): string {
  return isInstantiatedProperty(property)
    ? property.propertyDefinitionId
    : property.id;
}

function propertyPayload(
  entityId: string,
  propertyDefinitionId: string,
  apiValues: PropertyApiValues
): Record<string, unknown> {
  return { taskId: entityId, propertyDefinitionId, apiValues };
}

/** Notify the shell for task property saves from the Tasks UI. */
export async function constitorShellNotifyTaskPropertySaves(
  variables: BulkSaveEntityPropertiesInput
): Promise<void> {
  if (!inConstitorShell) return;
  for (const item of variables.properties) {
    if (item.entityType !== 'TASK') continue;
    const propertyId = propertyDefinitionId(item.property);
    let action: ConstitorTaskWriteAction = 'update';
    if (propertyId === SYSTEM_PROPERTY_IDS.STATUS) action = 'status';
    else if (propertyId === SYSTEM_PROPERTY_IDS.PROJECT) action = 'move';
    const result = await requestConstitorTaskWrite(
      action,
      propertyPayload(item.entityId, propertyId, item.apiValues)
    );
    if (!result.ok) {
      throw new Error(result.error ?? 'Constitor task write refused');
    }
  }
}
