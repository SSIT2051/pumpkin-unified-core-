# Documentation site

This directory is the Fumadocs (Next.js) documentation site for Pumpkin Unified Core.

```bash
npm ci
npm run dev
```

Build a static export with:

```bash
npm run build
```

For GitHub Pages, set the repository base path:

```bash
NEXT_PUBLIC_BASE_PATH=/pumpkin-unified-core- npm run build
```

The deployment workflow is `.github/workflows/docs.yml`. Content lives in `content/docs`; reference
pages for commands and permissions should stay in sync with the plugin source.
