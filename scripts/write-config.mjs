// Writes js/config.js from environment variables, for the Pages build.
//   TURN_CREDENTIALS_URL  URL returning a JSON array of ICE servers (e.g. Metered.ca)
//   TURN_URLS             comma-separated turn:/turns: URLs for a fixed server
//   TURN_USERNAME, TURN_CREDENTIAL   credentials for those URLs
// With nothing set it writes the default (direct links only).
import { writeFileSync } from 'node:fs';

const env = (k) => (process.env[k] || '').trim();
const urls = env('TURN_URLS').split(',').map((u) => u.trim()).filter(Boolean);
const config = {
  turnCredentialsUrl: env('TURN_CREDENTIALS_URL'),
  iceServers: urls.length ? [{ urls, username: env('TURN_USERNAME'), credential: env('TURN_CREDENTIAL') }] : [],
};

writeFileSync('js/config.js', `// Written by scripts/write-config.mjs at deploy time.
export default ${JSON.stringify(config, null, 2)};
`);
console.log(`TURN: ${config.turnCredentialsUrl ? 'credentials URL' : ''}${urls.length ? ` ${urls.length} fixed URL(s)` : ''}${!config.turnCredentialsUrl && !urls.length ? 'none configured' : ''}`);
