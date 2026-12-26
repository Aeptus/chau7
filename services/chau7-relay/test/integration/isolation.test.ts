import { runInDurableObject } from 'cloudflare:test';
import { env } from 'cloudflare:workers';
import { expect, it, vi } from 'vitest';

// Reuse both the session ID and bindings. Either case can run first, and
// the second must observe a clean runtime even though the worker is reused.
it.each([1, 2])('isolates session storage, relay credentials and spies (pass %i)', async () => {
  expect(JSON.parse(env.RELAY_AUTH_KEYS).current?.id).toBe('runtime-key');
  expect(env.RELAY_REVOKED_DEVICES).toBeUndefined();
  expect(vi.isMockFunction(crypto.subtle.sign)).toBe(false);

  const session = env.SESSION.get(env.SESSION.idFromName('isolation-test'));
  await runInDurableObject(session, async (_, state) => {
    expect(await state.storage.get('marker')).toBeUndefined();
    await state.storage.put('marker', true);
  });
  env.RELAY_AUTH_KEYS = '{}';
  env.RELAY_REVOKED_DEVICES = '["isolation-test"]';
  vi.spyOn(crypto.subtle, 'sign');
});
