#!/usr/bin/env node

import {access, writeFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {RegionTree} from '../../frontend/static/js/globe/region_tree.js';

const GLOBE_DIR = new URL('../../frontend/static/js/globe/', import.meta.url);
const OUTPUT = new URL('../../frontend/static/js/globe/region_colors.js', import.meta.url);
const DEFAULT_TOLERANCE = 1e-5;
const GRAYSCALE_MIN = 210;
const GRAYSCALE_MAX = 245;

function regionEntries(regions) {
    return regions instanceof Map ? [...regions.entries()] : Object.entries(regions);
}

function regionAt(regions, id) {
    return regions instanceof Map ? regions.get(id) : regions[id];
}

function visibilityThreshold(id, regions) {
    let threshold = -Infinity;
    let region = regionAt(regions, id);
    while (region) {
        const zoom = Number(region.minZoom ?? 0);
        if (zoom === Infinity) return Infinity;
        if (!Number.isNaN(zoom)) threshold = Math.max(threshold, zoom);
        if (region.parent === null) break;
        region = regionAt(regions, region.parent);
    }
    return threshold;
}

export function canBeVisibleTogether(firstId, secondId, regions) {
    return Math.max(
        visibilityThreshold(firstId, regions),
        visibilityThreshold(secondId, regions),
    ) !== Infinity;
}

function normalizeLongitude(lon) {
    return ((lon + 180) % 360 + 360) % 360 - 180;
}

function unwrapLongitude(lon, reference) {
    let unwrapped = lon;
    while (unwrapped - reference > 180) unwrapped -= 360;
    while (unwrapped - reference < -180) unwrapped += 360;
    return unwrapped;
}

function sharedBoundaryLength(ax, ay, bx, by, cx, cy, dx, dy, tolerance) {
    ax = normalizeLongitude(ax);
    bx = unwrapLongitude(normalizeLongitude(bx), ax);
    cx = unwrapLongitude(normalizeLongitude(cx), ax);
    dx = unwrapLongitude(normalizeLongitude(dx), cx);

    const midpoint = (ax + bx) / 2;
    const otherMidpoint = (cx + dx) / 2;
    const shift = 360 * Math.round((midpoint - otherMidpoint) / 360);
    cx += shift;
    dx += shift;

    const px = bx - ax;
    const py = by - ay;
    const length = Math.hypot(px, py);
    if (length <= tolerance) return 0;

    const ux = px / length;
    const uy = py / length;
    const qx = dx - cx;
    const qy = dy - cy;
    const start = (cx - ax) * ux + (cy - ay) * uy;
    const end = (dx - ax) * ux + (dy - ay) * uy;
    const overlapStart = Math.max(0, Math.min(start, end));
    const overlapEnd = Math.min(length, Math.max(start, end));
    const overlap = overlapEnd - overlapStart;
    const projectedLength = end - start;
    if (overlap <= tolerance || Math.abs(projectedLength) <= Number.EPSILON) return 0;

    const perpendicular = (distance) => {
        const amount = (distance - start) / projectedLength;
        const x = cx + qx * amount;
        const y = cy + qy * amount;
        return (x - ax) * -uy + (y - ay) * ux;
    };

    if (Math.max(Math.abs(perpendicular(overlapStart)), Math.abs(perpendicular(overlapEnd))) > tolerance) {
        return 0;
    }
    return overlap;
}

function visitSegmentCells(ax, ay, bx, by, cellSize, xCellCount, yCellStride, visit) {
    const startX = normalizeLongitude(ax);
    const endX = unwrapLongitude(normalizeLongitude(bx), startX);
    const startIx = Math.floor((startX + 180) / cellSize);
    const startIy = Math.floor((ay + 90) / cellSize);
    const endIx = Math.floor((endX + 180) / cellSize);
    const endIy = Math.floor((by + 90) / cellSize);
    const steps = Math.max(Math.abs(endIx - startIx), Math.abs(endIy - startIy));
    let previousX = NaN;
    let previousY = NaN;

    for (let step = 0; step <= steps; step++) {
        const ratio = steps === 0 ? 0 : step / steps;
        const ix = Math.floor((startX + (endX - startX) * ratio + 180) / cellSize);
        const iy = Math.floor((ay + (by - ay) * ratio + 90) / cellSize);
        if (ix === previousX && iy === previousY) continue;
        previousX = ix;
        previousY = iy;
        const wrappedX = (ix % xCellCount + xCellCount) % xCellCount;
        if (iy >= 0 && iy < yCellStride) visit(wrappedX, iy);
    }
}

/**
 * Skapar kanter från gemensamma gränssegment. Segment indexeras i geografiska
 * rutceller; kontrollen kräver tolerans och positiv gemensam längd, så en
 * kontakt i en enda punkt räknas inte.
 */
export function buildAdjacencyGraph(points, regions, {tolerance = DEFAULT_TOLERANCE} = {}) {
    if (!Number.isFinite(tolerance) || tolerance <= 0) {
        throw new Error('Toleransen måste vara ett positivt, ändligt tal');
    }

    const entries = regionEntries(regions);
    const graph = new Map(entries.map(([id]) => [id, new Set()]));
    const thresholds = new Map(entries.map(([id]) => [id, visibilityThreshold(id, regions)]));
    const canSeeTogether = (a, b) => Math.max(thresholds.get(a), thresholds.get(b)) !== Infinity;
    const segmentCount = entries.reduce(
        (total, [, region]) => total + region.rings.reduce((count, ring) => count + ring.length, 0),
        0,
    );

    const cellSize = Math.max(0.001, tolerance * 4);
    const xCellCount = Math.ceil(360 / cellSize);
    const yCellStride = Math.ceil(180 / cellSize) + 1;
    const buckets = new Map();
    const x1s = new Float64Array(segmentCount);
    const y1s = new Float64Array(segmentCount);
    const x2s = new Float64Array(segmentCount);
    const y2s = new Float64Array(segmentCount);
    const regionIndexes = new Uint32Array(segmentCount);
    const candidateSeenAt = new Uint32Array(segmentCount);
    let membershipCapacity = Math.max(segmentCount, 16);
    let membershipSegments = new Uint32Array(membershipCapacity);
    let membershipNext = new Int32Array(membershipCapacity);
    let membershipCount = 0;
    const regionIndex = new Map(entries.map(([id], index) => [id, index]));
    let segmentIndex = 0;

    const addMembership = (key, index) => {
        if (membershipCount === membershipCapacity) {
            membershipCapacity *= 2;
            const nextSegments = new Uint32Array(membershipCapacity);
            const nextLinks = new Int32Array(membershipCapacity);
            nextSegments.set(membershipSegments);
            nextLinks.set(membershipNext);
            membershipSegments = nextSegments;
            membershipNext = nextLinks;
        }
        membershipSegments[membershipCount] = index;
        membershipNext[membershipCount] = buckets.get(key) ?? -1;
        buckets.set(key, membershipCount++);
    };

    for (const [regionId, region] of entries) {
        for (const ring of region.rings) {
            for (let i = 0; i < ring.length; i++) {
                const first = points[ring[i]];
                const second = points[ring[(i + 1) % ring.length]];
                const [ax, ay] = first;
                const [bx, by] = second;
                const startX = normalizeLongitude(ax);
                const endX = unwrapLongitude(normalizeLongitude(bx), startX);
                if (Math.hypot(endX - startX, by - ay) <= tolerance) continue;

                const token = segmentIndex + 1;
                visitSegmentCells(ax, ay, bx, by, cellSize, xCellCount, yCellStride, (ix, iy) => {
                    for (let dx = -1; dx <= 1; dx++) {
                        const neighborX = (ix + dx + xCellCount) % xCellCount;
                        for (let dy = -1; dy <= 1; dy++) {
                            const neighborY = iy + dy;
                            if (neighborY < 0 || neighborY >= yCellStride) continue;
                            const key = neighborX * yCellStride + neighborY;
                            for (let membership = buckets.get(key); membership !== undefined && membership >= 0;) {
                                const candidate = membershipSegments[membership];
                                membership = membershipNext[membership];
                                if (candidateSeenAt[candidate] === token) continue;
                                candidateSeenAt[candidate] = token;
                                const otherId = entries[regionIndexes[candidate]][0];
                                if (otherId === regionId || !canSeeTogether(regionId, otherId)) continue;
                                if (sharedBoundaryLength(
                                    ax, ay, bx, by,
                                    x1s[candidate], y1s[candidate], x2s[candidate], y2s[candidate],
                                    tolerance,
                                ) <= tolerance) continue;
                                graph.get(regionId).add(otherId);
                                graph.get(otherId).add(regionId);
                            }
                        }
                    }
                });

                x1s[segmentIndex] = ax;
                y1s[segmentIndex] = ay;
                x2s[segmentIndex] = bx;
                y2s[segmentIndex] = by;
                regionIndexes[segmentIndex] = regionIndex.get(regionId);
                visitSegmentCells(ax, ay, bx, by, cellSize, xCellCount, yCellStride, (ix, iy) => {
                    addMembership(ix * yCellStride + iy, segmentIndex);
                });
                segmentIndex++;
            }
        }
    }

    return graph;
}

/** Föräldrar och barn får aldrig dela färg, oavsett gränsgeometri eller zoom. */
export function addHierarchyConstraints(graph, regions) {
    for (const [id, region] of regionEntries(regions)) {
        if (region.parent === null || !graph.has(id) || !graph.has(region.parent)) continue;
        graph.get(id).add(region.parent);
        graph.get(region.parent).add(id);
    }
    return graph;
}

export function buildColoringGraph(points, regions, options) {
    return addHierarchyConstraints(buildAdjacencyGraph(points, regions, options), regions);
}

function previousColorFor(previousColors, id) {
    return previousColors instanceof Map ? previousColors.get(id) : previousColors[id];
}

/** DSATUR med stabil ordningsbrytning och tidigare färger som förstahandsval. */
export function colorGraph(graph, previousColors = new Map(), {rootId = null} = {}) {
    const order = new Map([...graph.keys()].map((id, index) => [id, index]));
    const colors = new Map();
    if (rootId !== null) {
        if (!graph.has(rootId)) throw new Error(`Okänd rotregion: ${rootId}`);
        colors.set(rootId, 0);
    }

    while (colors.size < graph.size) {
        let selected;
        let selectedSaturation = -1;
        let selectedDegree = -1;
        let selectedOrder = Infinity;

        for (const [id, neighbors] of graph) {
            if (colors.has(id)) continue;
            const saturation = new Set([...neighbors].map((neighbor) => colors.get(neighbor))
                .filter((color) => color !== undefined)).size;
            const insertionOrder = order.get(id);
            if (saturation > selectedSaturation
                || (saturation === selectedSaturation && neighbors.size > selectedDegree)
                || (saturation === selectedSaturation && neighbors.size === selectedDegree && insertionOrder < selectedOrder)) {
                selected = id;
                selectedSaturation = saturation;
                selectedDegree = neighbors.size;
                selectedOrder = insertionOrder;
            }
        }

        const unavailable = new Set([...graph.get(selected)].map((neighbor) => colors.get(neighbor))
            .filter((color) => color !== undefined));
        if (rootId !== null && selected !== rootId) unavailable.add(0);
        const previous = previousColorFor(previousColors, selected);
        let color = Number.isSafeInteger(previous) && previous >= 0 && !unavailable.has(previous)
            ? previous
            : rootId !== null && selected !== rootId ? 1 : 0;
        while (unavailable.has(color)) color++;
        colors.set(selected, color);
    }

    return colors;
}

export function findColorConflicts(graph, colors) {
    const conflicts = [];
    for (const [id, neighbors] of graph) {
        for (const neighbor of neighbors) {
            if (id !== neighbor && colors.get(id) === colors.get(neighbor)) conflicts.push([id, neighbor]);
        }
    }
    return conflicts;
}

export function createGrayscalePalette(size) {
    const availableShades = GRAYSCALE_MAX - GRAYSCALE_MIN + 1;
    if (!Number.isSafeInteger(size) || size < 0 || size > availableShades) {
        throw new Error(`Gråskalan stöder 0–${availableShades} distinkta färger`);
    }

    return Array.from({length: size}, (_, index) => {
        const gray = size === 1
            ? GRAYSCALE_MAX
            : Math.round(GRAYSCALE_MAX - index * (GRAYSCALE_MAX - GRAYSCALE_MIN) / (size - 1));
        const channel = gray.toString(16).padStart(2, '0');
        return `#${channel}${channel}${channel}`;
    });
}

function geometryData(points, regions) {
    const adjustedLandscapeRegions = Object.fromEntries(
        Object.entries(regions.landscape).map(([id, region]) => [
            id,
            {
                ...region,
                rings: region.rings.map((ring) => ring.map((pointId) => pointId + points.world.length)),
            },
        ]),
    );
    const tree = new RegionTree({
        points: [...points.world, ...points.landscape],
        regions: {...regions.world, ...adjustedLandscapeRegions},
    });
    return tree;
}

async function loadPreviousColors() {
    try {
        await access(OUTPUT);
    } catch (error) {
        if (error.code === 'ENOENT') return new Map();
        throw error;
    }
    const generated = await import(OUTPUT.href);
    return generated.regionColors ?? new Map();
}

async function generate() {
    const [worldPoints, worldRegions, landscapePoints, landscapeRegions, {addCustomRegions}] = await Promise.all([
        import(new URL('world_points.js', GLOBE_DIR)),
        import(new URL('world_regions.js', GLOBE_DIR)),
        import(new URL('landscape_points.js', GLOBE_DIR)),
        import(new URL('landscape_regions.js', GLOBE_DIR)),
        import(new URL('custom_regions.js', GLOBE_DIR)),
    ]);
    const tree = geometryData(
        {world: worldPoints.points, landscape: landscapePoints.points},
        {world: worldRegions.regions, landscape: landscapeRegions.regions},
    );
    addCustomRegions(tree);

    const graph = buildAdjacencyGraph(tree.points, tree.regions);
    const adjacencyEdges = [...graph.values()].reduce((total, neighbors) => total + neighbors.size, 0) / 2;
    addHierarchyConstraints(graph, tree.regions);
    const colors = colorGraph(graph, await loadPreviousColors(), {rootId: tree.rootId});
    const conflicts = findColorConflicts(graph, colors);
    if (colors.size !== tree.regions.size || conflicts.length > 0) {
        throw new Error(`Ogiltig färgsättning: ${colors.size}/${tree.regions.size} regioner, ${conflicts.length} konflikter`);
    }

    const usedColors = new Set(colors.values());
    const paletteSize = Math.max(-1, ...usedColors) + 1;
    const palette = createGrayscalePalette(paletteSize);
    const output = [
        '// GENERERAD FIL - redigera inte. Skapa om med: node scripts/earth/generate-region-colors.mjs\n\n',
        `export const regionColors = new Map(${JSON.stringify([...colors])});\n`,
        `export const regionPalette = ${JSON.stringify(palette)};\n`,
    ].join('');
    await writeFile(OUTPUT, output);

    console.log(`Regions: ${tree.regions.size}`);
    console.log(`Geographic adjacency edges: ${adjacencyEdges}`);
    console.log(`Color constraints: ${[...graph.values()].reduce((total, neighbors) => total + neighbors.size, 0) / 2}`);
    console.log(`Colors used: ${usedColors.size}`);
    console.log(`Invalid color conflicts: ${conflicts.length}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    await generate();
}