import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  // Project pages are served from https://<user>.github.io/<repo>/
  base: '/hop/',
  plugins: [react()],
})
