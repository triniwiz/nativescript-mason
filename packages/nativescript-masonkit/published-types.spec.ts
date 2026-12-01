import { describe, expect, it } from 'vitest';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const PKG_ROOT = __dirname;

type AssetEntry = string | { glob: string; input: string; output: string };

function coversBarrel(assets: AssetEntry[], subdir: string): boolean {
  const exact = `packages/nativescript-masonkit/${subdir}/index.d.ts`;
  return assets.some((entry) => {
    if (typeof entry === 'string') return entry === exact;
    return entry.input.replace(/\/$/, '') === 'packages/nativescript-masonkit' && (entry.glob === '*/index.d.ts' || entry.glob === '**/index.d.ts' || entry.glob === `${subdir}/index.d.ts`);
  });
}

describe('published TypeScript barrel declarations', () => {
  it('ships every subdirectory index.d.ts in project.json build assets', () => {
    const project = JSON.parse(readFileSync(join(PKG_ROOT, 'project.json'), 'utf8'));
    const assets: AssetEntry[] = project.targets.build.options.assets;

    const barrels = readdirSync(PKG_ROOT, { withFileTypes: true })
      .filter((d) => d.isDirectory() && existsSync(join(PKG_ROOT, d.name, 'index.d.ts')))
      .map((d) => d.name)
      .sort();

    expect(barrels).toContain('scroll');
    expect(barrels).toContain('text');

    const missing = barrels.filter((dir) => !coversBarrel(assets, dir));
    expect(missing).toEqual([]);
  });
});
