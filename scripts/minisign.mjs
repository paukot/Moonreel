// SPDX-License-Identifier: GPL-3.0-or-later
// Checks a signature of minisign (https://jedisct1.github.io/minisign/#signature-format) as
// crates/updates/src/verify.rs does. Only the public half: nothing here can sign.
import { createHash, createPublicKey, verify } from 'node:crypto';

const PLACEHOLDER = 'PLACEHOLDER';
const BETWEEN = '\n\n';

const lines = (text) =>
  text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');

/** The key in the text of a `.pub` file, or null while the placeholder is there. */
export function readKey(text) {
  if (text.startsWith(PLACEHOLDER)) return null;
  const [line, ...more] = lines(text).filter((each) => !each.startsWith('untrusted comment:'));
  const bytes = Buffer.from(line ?? '', 'base64');
  if (more.length > 0 || bytes.length !== 42 || bytes.subarray(0, 2).toString() !== 'Ed') {
    throw new Error('not an Ed25519 key, which `minisign -G -E` makes');
  }
  return {
    id: bytes.subarray(2, 10),
    key: createPublicKey({
      key: { kty: 'OKP', crv: 'Ed25519', x: bytes.subarray(10).toString('base64url') },
      format: 'jwk',
    }),
  };
}

/** The comment that is signed too, or undefined. */
export const trustedComment = (signature) => /^trusted comment: (.*)$/.exec(lines(signature)[2] ?? '')?.[1];

/** Whether `key` made this signature, the text of a `.minisig` file, for these bytes. */
export function isSignedBy({ id, key }, signature, bytes) {
  const [untrusted, first, , second, ...more] = lines(signature);
  const signed = Buffer.from(first ?? '', 'base64');
  const comment = trustedComment(signature);
  if (!untrusted?.startsWith('untrusted comment:') || comment === undefined || !second || more.length > 0) return false;
  // `Ed` instead of `ED` is the old way, which `-l` asks for and the app refuses.
  if (signed.length !== 74 || signed.subarray(0, 2).toString() !== 'ED' || !signed.subarray(2, 10).equals(id)) {
    return false;
  }
  const own = signed.subarray(10);
  return (
    verify(null, createHash('blake2b512').update(bytes).digest(), key, own) &&
    verify(null, Buffer.concat([own, Buffer.from(comment)]), key, Buffer.from(second, 'base64'))
  );
}

/** One file, so that a list and its signature can never be served from two versions. */
export const join = (signature, json) => Buffer.concat([Buffer.from(lines(signature).join('\n') + BETWEEN), json]);

export function split(signed) {
  const at = signed.indexOf(BETWEEN);
  if (at < 0) throw new Error('not a signed list');
  return { signature: signed.subarray(0, at).toString(), json: signed.subarray(at + BETWEEN.length) };
}
