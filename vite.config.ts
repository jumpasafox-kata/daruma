import { readFileSync } from 'node:fs';

// Expose the package version to the page; Preferences shows it as the app
// version, so the number has one source of truth.
const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf-8')) as {
  version: string;
};

export default {
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },
};
