import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [react()],
  server: { port: 5178, strictPort: true },
  // The oldest Safari engine that macOS 13 ships.
  build: { target: 'safari16' },
})
