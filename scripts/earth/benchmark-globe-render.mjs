import {performance} from 'node:perf_hooks';
import * as geo from 'd3-geo';
import {createCanvasRenderer} from '../../frontend/static/js/globe/canvas_renderer.js';
import {RegionTree} from '../../frontend/static/js/globe/region_tree.js';
import {createGlobeProjection} from '../../frontend/static/js/globe/projection.js';
import {points as worldPoints} from '../../frontend/static/js/globe/world_render_lod.js';
import {regions as worldRegions} from '../../frontend/static/js/globe/world_render_lod.js';
import {points as landscapePoints} from '../../frontend/static/js/globe/landscape_points.js';
import {regions as landscapeRegions} from '../../frontend/static/js/globe/landscape_regions.js';
import {points as interactionPoints} from '../../frontend/static/js/globe/landscape_render_lod.js';
import {regions as interactionRegions} from '../../frontend/static/js/globe/landscape_render_lod.js';
import {regionColors, regionPalette} from '../../frontend/static/js/globe/region_colors.js';

const offset = worldPoints.length;
const adjustedLandscapeRegions = Object.fromEntries(
    Object.entries(landscapeRegions).map(([id, region]) => [
        id,
        {...region, rings: region.rings.map(ring => ring.map(pointId => pointId + offset))},
    ]),
);
const tree = new RegionTree({
    points: [...worldPoints, ...landscapePoints],
    regions: {...worldRegions, ...adjustedLandscapeRegions},
});
const renderer = createCanvasRenderer({
    geo,
    tree,
    regionColors,
    regionPalette,
    interactionRegions: {points: interactionPoints, regions: interactionRegions},
});
const context = {
    arc() {},
    beginPath() {},
    bezierCurveTo() {},
    clearRect() {},
    closePath() {},
    fill() {},
    lineTo() {},
    moveTo() {},
    stroke() {},
};
const drawFrame = index => {
    const center = [15 + index * 0.2, 60 + index * 0.1];
    const projection = createGlobeProjection(geo, {center, zoom: 4, width: 400, height: 400});
    renderer.draw({context, projection, center, zoom: 4, width: 400, height: 400, interactionActive: true});
};

try {
    const firstFrameStart = performance.now();
    drawFrame(0);
    const firstFrameMs = performance.now() - firstFrameStart;
    const frameTimes = [];
    for (let index = 1; index <= 30; index++) {
        const frameStart = performance.now();
        drawFrame(index);
        frameTimes.push(performance.now() - frameStart);
    }
    frameTimes.sort((a, b) => a - b);
    console.log(JSON.stringify({
        runtime: process.version,
        viewport: '400x400 CSS pixels; mock Canvas 2D context',
        worldRenderPoints: worldPoints.length,
        landscapeSourcePoints: landscapePoints.length,
        landscapeRenderPoints: interactionPoints.length,
        landscapeCount: Object.keys(landscapeRegions).length,
        firstFramePathBuildMs: Number(firstFrameMs.toFixed(2)),
        steadyFrameMedianMs: Number(frameTimes[Math.floor(frameTimes.length / 2)].toFixed(2)),
        steadyFrameP95Ms: Number(frameTimes[Math.floor(frameTimes.length * 0.95)].toFixed(2)),
        note: 'Measures JavaScript projection/path generation only; not browser Canvas rasterization, network loading, or device performance.',
    }, null, 2));
} finally {
    renderer.destroy();
}