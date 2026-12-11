import { describe, expect, it } from 'vitest';
import {
  constitorProjectDeepLinkName,
  constitorShellReportedPath,
} from './constitor-shell';

describe('constitorShellReportedPath', () => {
  it('reports mail with the folder tab', () => {
    expect(
      constitorShellReportedPath('/app/mail/abc', 's0.mail.tab=sent')
    ).toBe('/app/mail?s0.mail.tab=sent');
  });

  it('reports tasks with the tasks tab', () => {
    expect(
      constitorShellReportedPath(
        '/app/tasks',
        's0.tasks.tab=team-tasks&lang=nl'
      )
    ).toBe('/app/tasks?s0.tasks.tab=team-tasks');
  });

  it('reports projects with a named project filter', () => {
    expect(
      constitorShellReportedPath(
        '/app/tasks/projects',
        'project=Bouwplan&lang=en'
      )
    ).toBe('/app/tasks/projects?project=Bouwplan');
  });

  it('reports CRM with the list tab', () => {
    expect(
      constitorShellReportedPath('/app/companies', 's0.crm.tab=people')
    ).toBe('/app/companies?s0.crm.tab=people');
  });

  it('reports the section path for drive and calendar without extra query', () => {
    expect(constitorShellReportedPath('/app/drive/recent', '')).toBe(
      '/app/drive'
    );
    expect(constitorShellReportedPath('/app/calendar/week', 'lang=nl')).toBe(
      '/app/calendar'
    );
  });
});

describe('constitorProjectDeepLinkName', () => {
  it('is undefined outside the Constitor shell', () => {
    expect(
      constitorProjectDeepLinkName(
        '/app/tasks/projects',
        'project=Bouwplan'
      )
    ).toBeUndefined();
  });
});