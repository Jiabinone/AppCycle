import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

function readCargoVersion(): string {
  const currentDir = dirname(fileURLToPath(import.meta.url));
  const cargoTomlPath = resolve(currentDir, '../Cargo.toml');
  const content = readFileSync(cargoTomlPath, 'utf-8');
  const packageSection = content.match(/\[package\][\s\S]*?(?=\n\[|$)/)?.[0] ?? content;
  const match = packageSection.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error(`Failed to extract package version from ${cargoTomlPath}`);
  }
  return `v${match[1]}`;
}

export default defineConfig({
  base: '/AppCycle/',
  plugins: [react(), tailwindcss()],
  define: {
    __APP_VERSION__: JSON.stringify(readCargoVersion()),
  },
});
