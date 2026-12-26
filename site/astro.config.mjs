import { fileURLToPath } from 'node:url'
import { defineConfig } from 'astro/config'
import starlight from '@astrojs/starlight'
import { repository, sidebar, site } from './guide.mjs'

export default defineConfig({
  site: site.origin,
  base: site.pathname,
  vite: {
    resolve: {
      alias: { '@bokeh/contour': fileURLToPath(new URL('../typescript/dist/index.js', import.meta.url)) },
    },
  },
  devToolbar: { enabled: false },
  integrations: [starlight({
    title: 'Bokeh Contour',
    logo: { src: './src/contour.svg' },
    favicon: '/contour.svg',
    social: [{ icon: 'github', label: 'Source', href: repository }],
    components: {
      Head: './src/components/Head.astro',
      MarkdownContent: './src/components/GuideContent.astro',
    },
    customCss: ['./src/styles/palette.css', './src/styles/guide.css'],
    sidebar,
  })],
})
