// Unit tests for the first-release date: node --test (run by `npm run test:unit`).
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { firstReleaseOf } from './first.ts';

const detail = (...dates) => () => ({ releases: dates.map((date) => ({ release: { date } })) });

describe('first release', () => {
  it('takes the row field when the data has it, without reading the detail', () => {
    let read = false;
    const lazy = () => {
      read = true;
      return undefined;
    };
    assert.equal(firstReleaseOf({ firstReleased: '2026-01-02', updated: '2026-12-01' }, lazy), '2026-01-02');
    assert.equal(read, false);
  });
  it('falls back to the earliest release in the detail', () => {
    assert.equal(firstReleaseOf({ updated: '2026-12-01' }, detail('2026-12-01', '2026-03-04', '2026-06-01')), '2026-03-04');
  });
  it('falls back to the shown release with no detail', () => {
    assert.equal(firstReleaseOf({ updated: '2026-12-01' }), '2026-12-01');
    assert.equal(firstReleaseOf({ updated: '2026-12-01' }, () => undefined), '2026-12-01');
  });
});
