import { defineConfig } from 'vitepress';

const repo = 'https://github.com/triniwiz/nativescript-mason';

export default defineConfig({
  title: 'MasonKit',
  description: 'Web layout and HTML-shaped elements for NativeScript, powered by Rust and taffy.',
  base: '/nativescript-mason/',
  cleanUrls: true,
  lastUpdated: true,
  head: [['link', { rel: 'icon', type: 'image/svg+xml', href: '/nativescript-mason/logo.svg' }]],

  themeConfig: {
    logo: '/logo.svg',
    nav: [
      { text: 'Guide', link: '/guide/introduction', activeMatch: '/guide/' },
      { text: 'Frameworks', link: '/frameworks/', activeMatch: '/frameworks/' },
      { text: 'Elements', link: '/elements/', activeMatch: '/elements/' },
      { text: 'Styling', link: '/styling/', activeMatch: '/styling/' },
      { text: 'Contributing', link: '/contributing/', activeMatch: '/contributing/' },
      { text: 'npm', link: 'https://www.npmjs.com/package/@triniwiz/nativescript-masonkit' },
    ],

    sidebar: [
      {
        text: 'Guide',
        items: [
          { text: 'Introduction', link: '/guide/introduction' },
          { text: 'Installation', link: '/guide/installation' },
          { text: 'Quick start', link: '/guide/quick-start' },
          { text: 'How it works', link: '/guide/how-it-works' },
          { text: 'Mixing with NativeScript views', link: '/guide/mixing-views' },
          { text: 'Scrolling', link: '/guide/scrolling' },
          { text: 'Measuring elements', link: '/guide/measuring' },
          { text: 'Events', link: '/guide/events' },
          { text: 'Accessibility', link: '/guide/accessibility' },
          { text: 'innerHTML', link: '/guide/inner-html' },
          { text: 'CSS diagnostics', link: '/guide/diagnostics' },
        ],
      },
      {
        text: 'Frameworks',
        items: [
          { text: 'Overview', link: '/frameworks/' },
          { text: 'Plain NativeScript (XML / TS)', link: '/frameworks/core' },
          { text: 'Angular', link: '/frameworks/angular' },
          { text: 'Vue 3', link: '/frameworks/vue' },
          { text: 'Svelte Native', link: '/frameworks/svelte' },
          { text: 'React', link: '/frameworks/react' },
          { text: 'Solid', link: '/frameworks/solid' },
        ],
      },
      {
        text: 'Elements',
        items: [
          { text: 'Overview', link: '/elements/' },
          { text: 'MasonKit widgets', link: '/elements/widgets' },
          { text: 'HTML elements', link: '/elements/html' },
          { text: 'Text and inline content', link: '/elements/text' },
          { text: 'Lists', link: '/elements/lists' },
          { text: 'Forms and inputs', link: '/elements/forms' },
          { text: 'details and summary', link: '/elements/details' },
        ],
      },
      {
        text: 'Styling',
        items: [
          { text: 'How CSS applies', link: '/styling/' },
          { text: 'Units', link: '/styling/units' },
          { text: 'Box model and sizing', link: '/styling/box-model' },
          { text: 'Flexbox', link: '/styling/flexbox' },
          { text: 'Grid', link: '/styling/grid' },
          { text: 'Block, inline and float', link: '/styling/flow' },
          { text: 'Positioning', link: '/styling/positioning' },
          { text: 'Tables', link: '/styling/tables' },
          { text: 'Container queries', link: '/styling/container-queries' },
          { text: 'Typography', link: '/styling/typography' },
          { text: 'Backgrounds and borders', link: '/styling/backgrounds-borders' },
          { text: 'Effects and transforms', link: '/styling/effects' },
          { text: 'Property reference', link: '/styling/reference' },
        ],
      },
      {
        text: 'Platforms',
        items: [
          { text: 'Support matrix', link: '/platforms/' },
          { text: 'Windows', link: '/platforms/windows' },
          { text: 'Xbox', link: '/platforms/xbox' },
          { text: 'Linux', link: '/platforms/linux' },
          { text: 'HarmonyOS', link: '/platforms/harmonyos' },
          { text: 'Using Mason natively', link: '/platforms/native' },
        ],
      },
      {
        text: 'Contributing',
        items: [
          { text: 'Overview', link: '/contributing/' },
          { text: 'Building from source', link: '/contributing/building' },
          { text: 'Testing', link: '/contributing/testing' },
          { text: 'Architecture', link: '/contributing/architecture' },
        ],
      },
    ],

    socialLinks: [{ icon: 'github', link: repo }],
    editLink: { pattern: `${repo}/edit/main/docs/:path`, text: 'Edit this page on GitHub' },
    search: { provider: 'local' },
    outline: [2, 3],
    footer: { message: 'Released under the Apache 2.0 License.' },
  },
});
