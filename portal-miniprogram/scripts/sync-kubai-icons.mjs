#!/usr/bin/env node
/**
 * Sync authentic Kubai Icons (MIT, https://github.com/kubai087/kubai-icons)
 * into portal-miniprogram/assets/icons/ as crisp @3x PNGs using rsvg-convert.
 *
 * Usage:
 *   node scripts/sync-kubai-icons.mjs --source /tmp/kubai-icons
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(here, '..');
const outDir = path.join(projectRoot, 'assets', 'icons');

const args = process.argv.slice(2);
const opt = (name, fallback) => {
  const idx = args.indexOf(name);
  return idx >= 0 ? args[idx + 1] : fallback;
};
const sourceRoot = path.resolve(opt('--source', '/tmp/kubai-icons'));

const { ALL: LINE_ICONS } = await import(
  pathToFileURL(path.join(sourceRoot, 'styles/line/icons.mjs')).href
);
const { render: renderLine } = await import(
  pathToFileURL(path.join(sourceRoot, 'styles/line/kit.mjs')).href
);
const { ICONS: DUOTONE_ICONS } = await import(
  pathToFileURL(path.join(sourceRoot, 'styles/duotone/icons.mjs')).href
);
const { render: renderDuotone } = await import(
  pathToFileURL(path.join(sourceRoot, 'styles/duotone/kit.mjs')).href
);

// Semantic token hex colors (kept in sync with src/tokens.rs)
const TONES = {
  light: '#1E293B',
  dark: '#F1F5F9',
  'muted-light': '#64748B',
  'muted-dark': '#94A3B8',
  accent: '#10B981',
  'accent-dark': '#34D399',
  white: '#FFFFFF',
  danger: '#EF4444',
  warning: '#D97706',
  amber: '#F59E0B',
};

// Line icon manifest: [iconName, variant, tones[]]
const LINE_MANIFEST = [
  // Dock navigation (outline for inactive, fill for active)
  ['home', 'outline', ['muted-light', 'muted-dark']],
  ['home', 'fill', ['accent', 'accent-dark']],
  ['bookmark', 'outline', ['muted-light', 'muted-dark']],
  ['bookmark', 'fill', ['accent', 'accent-dark']],
  ['film', 'outline', ['muted-light', 'muted-dark']],
  ['film', 'fill', ['accent', 'accent-dark']],
  ['user', 'outline', ['muted-light', 'muted-dark']],
  ['user', 'fill', ['accent', 'accent-dark']],

  // Header & navigation actions
  ['search', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark', 'white']],
  ['rotate-cw', 'outline', ['light', 'dark', 'white']],
  ['chevron-left', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'white']],
  ['chevron-right', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'white']],
  ['chevron-up', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark', 'white']],
  ['chevron-down', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark', 'white']],
  ['arrow-right', 'outline', ['accent', 'accent-dark', 'muted-light', 'muted-dark']],
  ['arrow-up-right', 'outline', ['muted-light', 'muted-dark', 'accent', 'accent-dark', 'warning']],
  ['x', 'outline', ['light', 'dark', 'muted-light', 'muted-dark']],

  // Controls & metadata
  ['layout-grid', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['layout-list', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['calendar', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['clock', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['star', 'fill', ['amber']],
  ['sun', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['moon', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['monitor', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['globe', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['log-out', 'outline', ['danger', 'white']],
  ['copy', 'outline', ['light', 'dark', 'accent', 'accent-dark']],
  ['check', 'outline', ['accent', 'accent-dark', 'white']],
  ['circle-alert', 'outline', ['danger', 'warning', 'white']],
  ['circle-check', 'outline', ['accent', 'accent-dark', 'white']],
  ['info', 'outline', ['light', 'dark', 'accent', 'accent-dark', 'warning', 'white']],
  ['sliders', 'outline', ['light', 'dark', 'muted-light', 'muted-dark', 'accent', 'accent-dark']],
  ['play', 'fill', ['white', 'accent', 'accent-dark']],
];

// Duotone empty-state / placeholder icons: [iconName, primaryLight, secondaryLight, primaryDark, secondaryDark]
const DUOTONE_MANIFEST = [
  ['popcorn', '#475569', '#CBD5E1', '#94A3B8', '#334155'],
  ['inbox', '#475569', '#CBD5E1', '#94A3B8', '#334155'],
  ['clapperboard', '#475569', '#CBD5E1', '#94A3B8', '#334155'],
  ['flame', '#475569', '#CBD5E1', '#94A3B8', '#334155'],
  ['server', '#475569', '#CBD5E1', '#94A3B8', '#334155'],
  ['search', '#475569', '#CBD5E1', '#94A3B8', '#334155'],
  ['circle-arrow-up', '#059669', '#A7F3D0', '#34D399', '#065F46'],
];

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mp-kubai-icons-'));
fs.mkdirSync(outDir, { recursive: true });

// Clean previous icon PNGs so only Kubai Icons remain
for (const entry of fs.readdirSync(outDir)) {
  if (entry.endsWith('.png')) {
    fs.unlinkSync(path.join(outDir, entry));
  }
}

let generated = 0;
let totalBytes = 0;

function rasterize(svgText, outName, pxSize) {
  const svgPath = path.join(tmpDir, `${outName}.svg`);
  const pngPath = path.join(outDir, `${outName}.png`);
  fs.writeFileSync(svgPath, svgText);
  execFileSync('rsvg-convert', ['-w', String(pxSize), '-h', String(pxSize), svgPath, '-o', pngPath]);
  generated += 1;
  totalBytes += fs.statSync(pngPath).size;
}

try {
  for (const [name, variant, tones] of LINE_MANIFEST) {
    const def = LINE_ICONS[name];
    if (!def) throw new Error(`Missing Kubai Line icon: ${name}`);
    const suffix = variant === 'fill' ? 'fill' : 'line';
    for (const tone of tones) {
      const hex = TONES[tone];
      if (!hex) throw new Error(`Unknown tone: ${tone}`);
      const svg = renderLine(def, {
        s: 2,
        variant,
        color: hex,
        tones: { dark: hex },
        size: 64,
        id: `${name}-${suffix}-${tone}`,
      });
      rasterize(svg, `kb-${name}-${suffix}-${tone}`, 64);
    }
  }

  for (const [name, aLight, bLight, aDark, bDark] of DUOTONE_MANIFEST) {
    const def = DUOTONE_ICONS[name];
    if (!def) throw new Error(`Missing Kubai Duotone icon: ${name}`);
    const svgLight = renderDuotone(def, { size: 96, a: aLight, b: bLight, id: `${name}-duo-light` });
    rasterize(svgLight, `kb-duo-${name}-light`, 96);
    const svgDark = renderDuotone(def, { size: 96, a: aDark, b: bDark, id: `${name}-duo-dark` });
    rasterize(svgDark, `kb-duo-${name}-dark`, 96);
  }
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}

console.log(
  `Generated ${generated} Kubai Icons PNGs (${(totalBytes / 1024).toFixed(1)} KiB total) -> ${path.relative(projectRoot, outDir)}`,
);
