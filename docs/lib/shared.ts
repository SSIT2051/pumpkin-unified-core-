import { createGetUrl } from 'fumadocs-core/source';

export const appName = 'Pumpkin Unified Core';
export const docsRoute = '/docs';
export const docsImageRoute = '/og/docs';
export const siteUrl =
  process.env.NEXT_PUBLIC_SITE_URL ?? 'https://ssit2051.github.io/pumpkin-unified-core-';

export const gitConfig = {
  user: 'SSIT2051',
  repo: 'pumpkin-unified-core-',
  branch: 'main',
};

const getImageUrl = createGetUrl(docsImageRoute);

export function getPageImageUrl(page: { slugs: string[]; locale?: string }) {
  const segments = [...page.slugs, 'image.png'];
  return { segments, url: getImageUrl(segments, page.locale) };
}
