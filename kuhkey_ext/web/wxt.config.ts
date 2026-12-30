import { defineConfig } from 'wxt';
import tailwindcss from '@tailwindcss/vite';

// See https://wxt.dev/api/reference/wxt/interfaces/inlineconfig.html
export default defineConfig({
  vite: () => ({
    plugins: [tailwindcss()],
  }),
  manifest: {
    // public key, gives the extension the same id everywhere (eancgmdcfkepjejkboocdkjiicligfpl)
    // the desktop app only talks to this id, see kuhkey_desktop/src/register.rs
    key: 'MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA0MmcYKJzajRYrSJIeheZBysQ8GnjVm+2+ZsSRrQvOPlEZsgaRAbKvqEzosNZdX1k/avIP1JCiu77ocu6a266wxrVxBYvnVRKzDJ7r6bUYvySlDNT9aK5+0qeJkN0xj2REwbKg6L8BJxx1P17iZ+uXonNwhO9jUCOw4w3ohnoDlKNd5rNIeZsylHWzz4XEdjLifZL1yuyLEcqPVG2PAGZQBIYFZpUmm6iqQGK2r4lXb9QdaFtzaobax6BZubXK7fnZFNvYFCf4pzTSlGVO784v7XzQH97RUepFnZPkAD3KN0gfs+K+AzqNuiM6xoNlKuquWeB9mtB2wmjHaPWTcf5ewIDAQAB',
    // to get the vaults from the desktop app
    permissions: ['nativeMessaging'],
    // so the popup can load the rust/wasm code
    content_security_policy: {
      extension_pages: "script-src 'self' 'wasm-unsafe-eval'; object-src 'self';",
    },
  },
});
