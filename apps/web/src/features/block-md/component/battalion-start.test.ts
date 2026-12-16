import { SYSTEM_PROPERTY_IDS } from '@property/constants';
import type { Property } from '@property/types';
import { expect, it } from 'vitest';
import {
  advisedColleague,
  assigneeRefsWith,
  assigneesPropertyOf,
  battalionColleagues,
  isAssigned,
} from './battalion-start';

const user = (id: string, email: string) => ({ id, email, name: id });

it('lists only the saved agent colleagues, not the built-in entries', () => {
  expect(
    battalionColleagues([
      user('00000000-0000-0000-0000-00000000a1a1', 'Socius'),
      user('bot|cursor', 'Cursor'),
      user('bot|abc', '@bouwplan-assistent'),
    ]).map((agent) => agent.id)
  ).toEqual(['bot|abc']);
});

it('uses the Assignees placeholder when the task has none and assigns the colleague alone', () => {
  const property = assigneesPropertyOf([]);
  expect(property.propertyDefinitionId).toBe(SYSTEM_PROPERTY_IDS.ASSIGNEES);
  expect(assigneeRefsWith(property, 'bot|abc')).toEqual([
    { entity_id: 'bot|abc', entity_type: 'USER' },
  ]);
  expect(isAssigned(property, 'bot|abc')).toBe(false);
});

it('keeps the people on the task and adds the colleague once', () => {
  const property = {
    ...assigneesPropertyOf([]),
    value: [{ entity_id: 'person', entity_type: 'USER' }],
  } as Property;
  const refs = assigneeRefsWith(property, 'bot|abc');
  expect(refs.map((ref) => ref.entity_id)).toEqual(['person', 'bot|abc']);
  const again = { ...property, value: refs } as Property;
  expect(isAssigned(again, 'bot|abc')).toBe(true);
  expect(assigneeRefsWith(again, 'bot|abc')).toEqual(refs);
});

it('leaves out the internal agents and lists each colleague once', () => {
  expect(
    battalionColleagues([
      user('bot|1', '@curator'),
      user('bot|2', '@board-reporter'),
      user('bot|3', '@grok'),
      user('bot|4', '@battalion-sandbox'),
      user('bot|1', '@curator'),
      user('bot|5', '@Curator'),
      user('bot|6', '@fundamentum'),
    ]).map((agent) => agent.id)
  ).toEqual(['bot|1', 'bot|6']);
});

it('finds the advised colleague from the agent label on the task', () => {
  const colleagues = [user('bot|1', '@curator'), user('bot|6', '@fundamentum')];
  expect(advisedColleague(colleagues, ['urgent', 'agent: fundamentum'])?.id).toBe('bot|6');
  expect(advisedColleague(colleagues, ['Agent: Curator'])?.id).toBe('bot|1');
  expect(advisedColleague(colleagues, ['agent: nobody', 'other'])).toBeUndefined();
  expect(advisedColleague(colleagues, [])).toBeUndefined();
});
