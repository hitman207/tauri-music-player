import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';
import tailwindcss from 'tailwindcss';

export default defineConfig({
  root: 'src/frontend',
  plugins: [
    svelte({
      preprocess: [vitePreprocess()],
      compilerOptions: {
        dev: process.env.NODE_ENV === 'development'
      }
    })
  ],
  css: {
    postcss: {
      plugins: [
        tailwindcss({
          content: ['./src/frontend/**/*.{svelte,ts,js}']
        })
      ]
    }
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ['**/src/tauri/**']
    }
  },
  build: {
    target: 'esnext',
    outDir: '../../dist',
    emptyOutDir: true
  }
});
