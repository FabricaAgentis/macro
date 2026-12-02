import FaviconSvg from '@icon/macro-logo.svg?raw';
import FaviconBadgeSvg from '@icon/macro-logo-badge.svg?raw';

/**
 * Constitor patch P-6: the live favicon stays an SVG, so the Constitor mark
 * keeps its dark variant. The arc follows the browser's colour scheme (ink
 * `#16202E` on light, chalk `#F6F4EF` on dark), the same as the static
 * `macro-favicon.svg` in index.html; the copper square and the notification
 * badge are drawn in the SVG itself. Before this patch the favicon was painted
 * on a canvas into a `data:image/png` in the theme accent, which has no dark
 * variant and replaced the dark-aware SVG after sign-in (constituo #1754).
 */
const FAVICON_ARC_LIGHT = '#16202E';
const FAVICON_ARC_DARK = '#F6F4EF';
const FAVICON_SCHEME_STYLE = `<style>.arc{stroke:${FAVICON_ARC_LIGHT}}@media(prefers-color-scheme:dark){.arc{stroke:${FAVICON_ARC_DARK}}}</style>`;

let currentFaviconLink: HTMLLinkElement | null = null;
let requestedIcon = '';

function setFavicon(url: string): void {
  if (!currentFaviconLink?.isConnected) {
    document
      .querySelectorAll('link[rel*="icon"]')
      .forEach((link) => link.remove());
    currentFaviconLink = document.createElement('link');
    currentFaviconLink.rel = 'icon';
    currentFaviconLink.type = 'image/svg+xml';
    document.head.appendChild(currentFaviconLink);
  }
  currentFaviconLink.href = url;
}

/** escapes a color value for use in SVG */
function escapeColorForSvg(color: string): string {
  return color.replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

/** insert color and url encode SVG */
function processSvg(svg: string, color: string) {
  return `data:image/svg+xml,${encodeURIComponent(svg.replace(/currentColor/g, escapeColorForSvg(color)))}`;
}

/**
 * The mark with its arc in the scheme colours instead of one fixed colour,
 * and optionally a notification badge in the cut-out corner.
 */
function schemeAwareSvg(svg: string, badgeColor?: string): string {
  let out = svg
    .replace(/stroke="currentColor"/g, 'class="arc"')
    .replace(/(<svg\b[^>]*>)/, `$1${FAVICON_SCHEME_STYLE}`);
  if (badgeColor !== undefined) {
    out = out.replace(
      /<\/svg>\s*$/,
      `<circle r="16" cx="112" cy="16" fill="${escapeColorForSvg(badgeColor)}"/></svg>`
    );
  }
  return `data:image/svg+xml,${encodeURIComponent(out)}`;
}

/**
 * Return a data url for the macro logo svg filled with the given color.
 */
export function getFaviconUrl(color: string) {
  return processSvg(FaviconSvg, color);
}

/**
 * Update the site's live favicon, and optionally a notification badge with its
 * own color. The mark itself keeps the Constitor colours in light and dark;
 * `faviconColor` is the badge colour when no `badgeColor` is given.
 */
export function updateFavicon(
  faviconColor: string,
  badgeColor?: string,
  hasBadge?: boolean
): void {
  const key = JSON.stringify([faviconColor, badgeColor, !!hasBadge]);
  if (key === requestedIcon && currentFaviconLink?.isConnected) return;
  requestedIcon = key;
  setFavicon(
    hasBadge
      ? schemeAwareSvg(FaviconBadgeSvg, badgeColor || faviconColor)
      : schemeAwareSvg(FaviconSvg)
  );
}
