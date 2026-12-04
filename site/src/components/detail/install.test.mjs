// Unit tests for the install link and host command: node --test (run by `npm run test:unit`).
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { hostCommand, hostRegistryName, installPath } from './install.ts';

const bot = (origin, channel = 'stable', source = origin) => ({
  appId: 'io.github.example.ping',
  version: '1.2.0',
  origin,
  channel,
  registry: { id: 'REGID', source },
});

describe('install link', () => {
  it('does not pin a stable release', () => {
    assert.equal(installPath(bot('community')), '/install-bot?registry=REGID&app_id=io.github.example.ping');
  });
  it('pins a prerelease', () => {
    assert.equal(installPath(bot('community', 'prerelease')), '/install-bot?registry=REGID&app_id=io.github.example.ping&version=1.2.0');
  });
  it('pins a version the reader picked', () => {
    assert.match(installPath(bot('official'), '1.0.0'), /&version=1\.0\.0$/);
  });
});

describe('host command', () => {
  it('names the official registry', () => {
    assert.equal(hostCommand(bot('official')), 'zaun-host bot install --community COMMUNITY_ID --registry official io.github.example.ping');
  });
  it('names the community registry and pins only a prerelease', () => {
    assert.equal(hostCommand(bot('community')), 'zaun-host bot install --community COMMUNITY_ID --registry community io.github.example.ping');
    assert.equal(
      hostCommand(bot('community', 'prerelease')),
      'zaun-host bot install --community COMMUNITY_ID --registry community io.github.example.ping@1.2.0',
    );
    assert.match(hostCommand(bot('community'), '1.1.0'), / io\.github\.example\.ping@1\.1\.0$/);
  });
  it('uses the source name of another registry, never a built-in name', () => {
    assert.equal(hostRegistryName(bot('third_party', 'stable', 'Acme Labs')), 'acme-labs');
    assert.equal(hostRegistryName(bot('third_party', 'stable', 'official')), 'official-registry');
    assert.equal(hostRegistryName(bot('third_party', 'stable', 'community')), 'community-registry');
  });
});
