import type { IUser } from '@core/user';
import { buildTaskAssigneesDefaultProperty } from '@entity/extractors-property/property-helpers';
import { SYSTEM_PROPERTY_IDS } from '@property/constants';
import type { EntityReference, Property } from '@property/types';
import { isEntityProperty } from '@property/utils/typeGuards';

/**
 * P-24 (constituo item 4, bundle 1): "Start in Battalion" is the same act as assigning the task by
 * hand to an agent colleague. Socius's own assign event then reaches the bridge, so the shell is
 * not told anything and no Company OS task is made.
 */

/**
 * The agent colleagues the Assignee picker lists that the bridge can run: the saved agents, which
 * carry their handle as `@handle`. The built-in Socius, Cursor and Codex entries are left out.
 */
export function battalionColleagues(agents: readonly IUser[]): IUser[] {
  const seen = new Set<string>();
  return agents.filter((agent) => {
    if (!agent.id.startsWith('bot|') || !agent.email.startsWith('@')) return false;
    // Constitor, 16 December 2026: internal agents are never started from a task, and each colleague shows once.
    if (INTERNAL_HANDLES.has(handleOf(agent))) return false;
    const key = handleOf(agent);
    if (seen.has(agent.id) || seen.has(key)) return false;
    seen.add(agent.id);
    seen.add(key);
    return true;
  });
}

/** Agents that run for the platform itself: the board update, the coding bot and the test sandbox. */
const INTERNAL_HANDLES = new Set(['board-reporter', 'grok', 'grok-bot', 'battalion-sandbox']);

/** The colleague's handle without its '@', lower case: '@curator' is 'curator'. */
export function handleOf(agent: Pick<IUser, 'email'>): string {
  return agent.email.replace(/^@/, '').trim().toLowerCase();
}

/** The label the morning board update puts on a task: 'agent: <handle>'. */
export const ADVICE_LABEL = 'agent: ';

/**
 * The colleague the morning board update advises for this task (Constitor, 16 December 2026): the first label
 * 'agent: <handle>' on the task whose handle is a colleague. None when the task has no such label.
 */
export function advisedColleague(
  colleagues: readonly IUser[],
  labelTexts: readonly string[]
): IUser | undefined {
  for (const text of labelTexts) {
    const value = text.trim().toLowerCase();
    if (!value.startsWith(ADVICE_LABEL)) continue;
    const handle = value.slice(ADVICE_LABEL.length).trim();
    const found = colleagues.find((agent) => handleOf(agent) === handle);
    if (found) return found;
  }
  return undefined;
}

/** The task's Assignees property: the saved one, or the placeholder a first assignment fills. */
export function assigneesPropertyOf(properties: readonly Property[]): Property {
  return (
    properties.find(
      (property) =>
        property.propertyDefinitionId === SYSTEM_PROPERTY_IDS.ASSIGNEES
    ) ?? buildTaskAssigneesDefaultProperty()
  );
}

/** The people already on the task, plus the colleague once. */
export function assigneeRefsWith(
  property: Property,
  colleagueId: string
): EntityReference[] {
  const current = isEntityProperty(property) ? (property.value ?? []) : [];
  if (current.some((ref) => ref.entity_id === colleagueId)) return current;
  return [...current, { entity_id: colleagueId, entity_type: 'USER' }];
}

/** True when the colleague is already an assignee, so assigning again changes nothing. */
export function isAssigned(property: Property, colleagueId: string): boolean {
  return (
    isEntityProperty(property) &&
    (property.value ?? []).some((ref) => ref.entity_id === colleagueId)
  );
}
