import {writeFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {points as worldPoints} from '../../frontend/static/js/globe/world_points.js';
import {regions as worldRegions} from '../../frontend/static/js/globe/world_regions.js';
import {points as landscapePoints} from '../../frontend/static/js/globe/landscape_points.js';
import {regions as landscapeRegions} from '../../frontend/static/js/globe/landscape_regions.js';
import {
    buildRenderLod,
    LANDSCAPE_RENDER_LOD_TOLERANCE_DEGREES,
    RENDER_LOD_TOLERANCE_DEGREES,
} from './world-render-lod.mjs';

function renderLodSource(points, regions, tolerance, description) {
    const renderLod = buildRenderLod(points, regions, tolerance);
    const source =
        `// GENERATED FILE - render-only level of detail derived from the ${description} source geometry.\n\n` +
        `export const points = ${JSON.stringify(renderLod.points)};\n` +
        `export const regions = ${JSON.stringify(renderLod.regions)};\n`;
    return {renderLod, source};
}

const worldOutputPath = fileURLToPath(new URL('../../frontend/static/js/globe/world_render_lod.js', import.meta.url));
const landscapeOutputPath = fileURLToPath(new URL('../../frontend/static/js/globe/landscape_render_lod.js', import.meta.url));
const world = renderLodSource(worldPoints, worldRegions, RENDER_LOD_TOLERANCE_DEGREES, `${worldPoints.length}-point world`);
const landscapes = renderLodSource(
    landscapePoints,
    landscapeRegions,
    LANDSCAPE_RENDER_LOD_TOLERANCE_DEGREES,
    `${landscapePoints.length}-point landscape`,
);

await Promise.all([
    writeFile(worldOutputPath, world.source),
    writeFile(landscapeOutputPath, landscapes.source),
]);
console.log(`World render-Lod points: ${world.renderLod.points.length}`);
console.log(`Landscape render-Lod points: ${landscapes.renderLod.points.length}`);