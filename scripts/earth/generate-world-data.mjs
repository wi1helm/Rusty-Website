#!/usr/bin/env node
// Genererar två filer från Natural Earth 50m land (public domain):
//   static/js/globe/world-points.js   = alla punkter   points[id] = [lon, lat]
//   static/js/globe/world-regions.js  = regionträdet   (just nu bara roten "jorden")
//
// En ring är en lista av punkt-id:n; sista kopplas automatiskt till första.
// Varje landmassa/ö är en egen ring med egna punkter.
// Alla latituder behålls; MapLibre renderar jorden i globprojektion, inte Web Mercator.
// Körs sällan:  ./generate-world-data.sh

import {mkdir, writeFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';

const SOURCE =
    'https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_land.geojson';
const OUT_DIR = fileURLToPath(new URL('../../static/js/globe/', import.meta.url));
const DECIMALS = 3; // ~100 m

const round = (n) => Number(n.toFixed(DECIMALS));

const res = await fetch(SOURCE);
if (!res.ok) throw new Error(`Kunde inte hämta data: ${res.status}`);
const geo = await res.json();

const points = [];
const rings = [];

for (const f of geo.features) {
    const polys = f.geometry.type === 'Polygon' ? [f.geometry.coordinates] : f.geometry.coordinates;
    for (const poly of polys) {
        const coords = poly[0].map(([lon, lat]) => [round(lon), round(lat)]); // bara yttre ring

        const clean = [];
        for (const c of coords) {
            const last = clean[clean.length - 1];
            if (!last || last[0] !== c[0] || last[1] !== c[1]) clean.push(c);
        }
        const first = clean[0];
        const end = clean[clean.length - 1];
        if (clean.length > 1 && first[0] === end[0] && first[1] === end[1]) clean.pop();
        if (clean.length < 3) continue;

        rings.push(clean.map((c) => points.push(c) - 1));
    }
}

const header = (what) =>
    `// GENERERAD FIL - redigera inte. ${what}\n// Skapa om med: scripts/earth/generate-world-data.sh\n\n`;

const pointsJs =
    header('Alla punkter: points[id] = [lon, lat].') +
    `export const points = [\n${points.map((p) => JSON.stringify(p)).join(',\n')}\n];\n`;

const regionsJs =
    header('Regionträd. Ringar refererar till punkt-id:n i world-points.js.') +
    `export const regions = {\n  jorden: {\n    name: 'Jorden',\n    parent: null,\n    rings: [\n` +
    rings.map((r) => `      ${JSON.stringify(r)}`).join(',\n') +
    `\n    ],\n  },\n};\n`;

await mkdir(OUT_DIR, {recursive: true});
await writeFile(OUT_DIR + 'world-points.js', pointsJs);
await writeFile(OUT_DIR + 'world-regions.js', regionsJs);

console.log(`Punkter: ${points.length}, ringar: ${rings.length}`);
console.log(`world-points.js ${(pointsJs.length / 1024).toFixed(0)} kB, world-regions.js ${(regionsJs.length / 1024).toFixed(0)} kB`);