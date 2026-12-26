import { expect, test } from 'vitest';
import { readAttachment } from '../../src/socket-attachment';

const read = (value: unknown) => readAttachment({ deserializeAttachment: () => value });

test('accepts paired devices, anonymous pairing windows and closed viewer records', () => {
  const mac = { role: 'mac', deviceId: 'device', keyId: 'active' };
  const phone = { ...mac, role: 'ios', phoneId: 'paired' };
  const joined = {
    role: 'viewer',
    viewer: { code: 'abcdefgh', viewerId: 'viewer', closed: false }
  };
  const closed = { role: 'viewer', viewer: { code: '', viewerId: null, closed: true } };
  for (const valid of [mac, phone, joined, closed]) expect(read(valid)).toEqual(valid);
});

test('rejects unreadable, incomplete and mismatched attachments', () => {
  expect(
    readAttachment({
      deserializeAttachment() {
        throw new Error('unreadable');
      }
    })
  ).toBeNull();
  for (const invalid of [
    null,
    [],
    { role: 'mac' },
    { role: 'ios', deviceId: 'd', keyId: 'k', phoneId: [] },
    { role: 'viewer', viewer: { code: '', viewerId: null, closed: false } },
    { role: 'viewer', viewer: { code: 'abcdefgh', viewerId: 7, closed: false } },
    { role: 'viewer', viewer: { code: 'abcdefgh', viewerId: null, closed: 'false' } }
  ])
    expect(read(invalid)).toBeNull();
});
