import { reset } from 'cloudflare:test';
import { env } from 'cloudflare:workers';
import { afterEach, beforeEach, vi } from 'vitest';

const initialKeys = env.RELAY_AUTH_KEYS;

beforeEach(async () => {
  // Let the previous case's socket close events run before deleting its DOs.
  await scheduler.wait(0);
  await reset();
});

// Storage resets do not undo simulated deployments or Web Crypto spies.
afterEach(() => {
  env.RELAY_AUTH_KEYS = initialKeys;
  delete env.RELAY_REVOKED_DEVICES;
  vi.restoreAllMocks();
});
