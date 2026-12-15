#!/usr/bin/env node

import {mkdtemp, mkdir, readFile, rm, writeFile} from 'node:fs/promises';
import {spawnSync} from 'node:child_process';
import {dirname, join} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {buildRenderLod, LANDSCAPE_RENDER_LOD_TOLERANCE_DEGREES} from './world-render-lod.mjs';

const DIR = fileURLToPath(new URL('../../frontend/static/js/globe/', import.meta.url));
const INPUT = new URL('./distrikt.geojson', import.meta.url);

const LANDSCAPES = new Map([
    ['101', 'Skåne'],
    ['102', 'Blekinge'],
    ['103', 'Öland'],
    ['104', 'Halland'],
    ['105', 'Småland'],
    ['106', 'Gotland'],
    ['107', 'Västergötland'],
    ['108', 'Östergötland'],
    ['109', 'Bohuslän'],
    ['110', 'Dalsland'],
    ['211', 'Närke'],
    ['212', 'Södermanland'],
    ['213', 'Värmland'],
    ['214', 'Västmanland'],
    ['215', 'Uppland'],
    ['217', 'Dalarna'],
    ['316', 'Gästrikland'],
    ['318', 'Hälsingland'],
    ['319', 'Härjedalen'],
    ['320', 'Medelpad'],
    ['321', 'Ångermanland'],
    ['322', 'Jämtland'],
    ['323', 'Västerbotten'],
    ['324', 'Lappland'],
    ['325', 'Norrbotten'],
]);

export function landscapeForDistrictCode(code) {
    const districtCode = String(code ?? '').padStart(6, '0');
    const landscapeCode = districtCode.slice(0, 3);
    const name = LANDSCAPES.get(landscapeCode);
    if (!/^\d{6}$/.test(districtCode) || !name) {
        throw new Error(`Okänd landskapskod i distriktskod: ${code}`);
    }
    return {id: `landskap-${landscapeCode}`, name, code: Number(landscapeCode)};
}

function landscapeForCode(code) {
    const landscapeCode = String(code ?? '').padStart(3, '0');
    const name = LANDSCAPES.get(landscapeCode);
    if (!/^\d{3}$/.test(landscapeCode) || !name) {
        throw new Error(`Okänd landskapskod: ${code}`);
    }
    return {id: `landskap-${landscapeCode}`, name, code: Number(landscapeCode)};
}

export function landscapeDataFromFeatures(features) {
    const points = [];
    const regions = {};

    for (const feature of features) {
        const geometry = feature.geometry;
        if (!geometry || !['Polygon', 'MultiPolygon'].includes(geometry.type)) {
            throw new Error('Landskapsgeometrin måste vara en Polygon eller MultiPolygon');
        }

        const landscape = landscapeForCode(feature.properties?.code);
        if (regions[landscape.id]) throw new Error(`Dubblerad landskapsgeometri: ${landscape.id}`);
        const polygons = geometry.type === 'Polygon'
            ? [geometry.coordinates]
            : geometry.coordinates;
        const rings = [];

        for (const polygon of polygons) {
            const clean = [];
            for (const [lon, lat] of polygon[0] ?? []) {
                const point = [Number(lon.toFixed(6)), Number(lat.toFixed(6))];
                const last = clean.at(-1);
                if (!last || last[0] !== point[0] || last[1] !== point[1]) clean.push(point);
            }

            if (clean.length > 1) {
                const first = clean[0];
                const last = clean.at(-1);
                if (first[0] === last[0] && first[1] === last[1]) clean.pop();
            }

            if (clean.length >= 3) rings.push(clean.map((point) => points.push(point) - 1));
        }

        if (rings.length === 0) continue;

        regions[landscape.id] = {
            name: landscape.name,
            code: landscape.code,
            parent: 'jorden',
            minZoom: 4,
            rings,
        };
    }

    return {points, regions};
}

function runOgr2ogr(args) {
    const result = spawnSync('ogr2ogr', args, {encoding: 'utf8'});
    if (result.error) {
        throw new Error(`Kunde inte köra ogr2ogr: ${result.error.message}`);
    }
    if (result.status !== 0) {
        throw new Error(`ogr2ogr misslyckades: ${result.stderr || result.stdout}`);
    }
}

async function dissolveAndClipDistricts() {
    const tempDir = await mkdtemp(join(dirname(DIR), '.landscape-generation-'));
    const maskPath = join(tempDir, 'land-mask.geojson');
    const validMaskPath = join(tempDir, 'land-mask-valid.geojson');
    const outputPath = join(tempDir, 'landscapes.geojson');

    try {
        const [{points}, {regions}] = await Promise.all([
            import(new URL('../../frontend/static/js/globe/world_points.js', import.meta.url)),
            import(new URL('../../frontend/static/js/globe/world_regions.js', import.meta.url)),
        ]);
        const root = regions.jorden;
        const coordinates = root.rings.map((ring) => {
            const outline = ring.map((pointId) => points[pointId]);
            return [[...outline, outline[0]]];
        });
        const landMask = {
            type: 'FeatureCollection',
            features: [{
                type: 'Feature',
                properties: {id: 'land'},
                geometry: {type: 'MultiPolygon', coordinates},
            }],
        };
        await writeFile(maskPath, JSON.stringify(landMask));

        runOgr2ogr(['-makevalid', '-f', 'GeoJSON', validMaskPath, maskPath]);
        runOgr2ogr([
            '-f', 'GeoJSON', outputPath, INPUT.pathname,
            '-dialect', 'SQLite',
            '-sql', 'SELECT substr(CAST(distriktskod AS TEXT), 1, 3) AS code, ST_Union(geometry) AS geometry FROM distrikt GROUP BY code',
            '-clipsrc', validMaskPath,
        ]);

        return JSON.parse(await readFile(outputPath, 'utf8')).features;
    } finally {
        await rm(tempDir, {recursive: true, force: true});
    }
}

async function generate() {
    const features = await dissolveAndClipDistricts();
    const {points, regions} = landscapeDataFromFeatures(features);
    const header = '// GENERERAD FIL - redigera inte.\n\n';

    await mkdir(DIR, {recursive: true});
    await writeFile(
        DIR + 'landscape_points.js',
        header + `export const points = ${JSON.stringify(points)};\n`,
    );
    await writeFile(
        DIR + 'landscape_regions.js',
        header + `export const regions = ${JSON.stringify(regions)};\n`,
    );

    const renderLod = buildRenderLod(points, regions, LANDSCAPE_RENDER_LOD_TOLERANCE_DEGREES);
    await writeFile(
        DIR + 'landscape_render_lod.js',
        header + `export const points = ${JSON.stringify(renderLod.points)};\n` +
            `export const regions = ${JSON.stringify(renderLod.regions)};\n`,
    );

    console.log(`Landskap: ${Object.keys(regions).length}`);
    console.log(`Punkter: ${points.length}`);
    console.log(`Render-Lod punkter: ${renderLod.points.length}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    await generate();
}