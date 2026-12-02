import { afterEach, describe, expect, it } from 'vitest';
import { updateFavicon } from './favicon';

function liveIcons() {
  return [...document.querySelectorAll<HTMLLinkElement>('link[rel*="icon"]')];
}

function decoded(link: HTMLLinkElement) {
  return decodeURIComponent(link.href.replace(/^data:image\/svg\+xml,/, ''));
}

describe('updateFavicon (Constitor patch P-6)', () => {
  afterEach(() => {
    document.head.innerHTML = '';
  });

  it('keeps an SVG favicon with a dark variant instead of a PNG', () => {
    document.head.innerHTML =
      '<link rel="icon" href="/app/macro-favicon.svg" type="image/svg+xml">';
    updateFavicon('#BD6A42', '#BD6A42', false);
    const icons = liveIcons();
    expect(icons).toHaveLength(1);
    expect(icons[0].type).toBe('image/svg+xml');
    expect(icons[0].href.startsWith('data:image/svg+xml,')).toBe(true);
    const svg = decoded(icons[0]);
    expect(svg).toContain('.arc{stroke:#16202E}');
    expect(svg).toContain(
      '@media(prefers-color-scheme:dark){.arc{stroke:#F6F4EF}}'
    );
    expect(svg).toContain('fill="#BD6A42"');
    expect(svg).not.toContain('currentColor');
    expect(svg).not.toContain('<circle');
  });

  it('draws the notification badge inside the same SVG', () => {
    updateFavicon('#BD6A42', '#BD6A42', true);
    const svg = decoded(liveIcons()[0]);
    expect(svg).toContain('mask="url(#hole)"');
    expect(svg).toContain(
      '<circle r="16" cx="112" cy="16" fill="#BD6A42"/></svg>'
    );
    expect(svg).toContain('@media(prefers-color-scheme:dark)');
  });
});
