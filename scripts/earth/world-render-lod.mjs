import {sphericalRingSignedArea} from "../../frontend/static/js/globe/drawing_geometry.js";

export const RENDER_LOD_TOLERANCE_DEGREES = 0.06;
export const LANDSCAPE_RENDER_LOD_TOLERANCE_DEGREES = 0.002;

function squaredDistanceToSegment(point, start, end) {
    const dx = end[0] - start[0];
    const dy = end[1] - start[1];
    const lengthSquared = dx * dx + dy * dy;
    const amount = lengthSquared === 0
        ? 0
        : Math.max(0, Math.min(1, ((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / lengthSquared));
    const x = start[0] + amount * dx;
    const y = start[1] + amount * dy;
    return (point[0] - x) ** 2 + (point[1] - y) ** 2;
}

function simplifyArc(ring, positions, projectedPoints, toleranceSquared) {
    if (positions.length < 3) return positions.map(position => ring[position]);

    const keep = new Set([0, positions.length - 1]);
    const pending = [[0, positions.length - 1]];
    while (pending.length) {
        const [start, end] = pending.pop();
        let farthest = -1;
        let greatestDistance = toleranceSquared;
        for (let index = start + 1; index < end; index++) {
            const distance = squaredDistanceToSegment(
                projectedPoints[positions[index]],
                projectedPoints[positions[start]],
                projectedPoints[positions[end]],
            );
            if (distance > greatestDistance) {
                greatestDistance = distance;
                farthest = index;
            }
        }
        if (farthest < 0) continue;
        keep.add(farthest);
        pending.push([start, farthest], [farthest, end]);
    }

    return [...keep].sort((a, b) => a - b).map(position => ring[positions[position]]);
}

export function simplifyRing(points, ring, tolerance = RENDER_LOD_TOLERANCE_DEGREES) {
    if (ring.length <= 3 || tolerance <= 0) return [...ring];

    const coordinates = [];
    let previousLongitude = points[ring[0]][0];
    let unwrappedLongitude = previousLongitude;
    let latitudeSum = 0;
    for (let index = 0; index < ring.length; index++) {
        const [longitude, latitude] = points[ring[index]];
        if (index > 0) {
            let delta = longitude - previousLongitude;
            while (delta > 180) delta -= 360;
            while (delta < -180) delta += 360;
            unwrappedLongitude += delta;
        }
        previousLongitude = longitude;
        latitudeSum += latitude;
        coordinates.push([unwrappedLongitude, latitude]);
    }

    const longitudeScale = Math.cos(latitudeSum / ring.length * Math.PI / 180);
    const projectedPoints = coordinates.map(([longitude, latitude]) => [longitude * longitudeScale, latitude]);
    const firstAnchor = Math.floor(ring.length / 3);
    const secondAnchor = Math.floor(ring.length * 2 / 3);
    const firstArc = Array.from({length: firstAnchor + 1}, (_, index) => index);
    const secondArc = Array.from({length: secondAnchor - firstAnchor + 1}, (_, index) => firstAnchor + index);
    const thirdArc = Array.from({length: ring.length - secondAnchor}, (_, index) => secondAnchor + index);
    thirdArc.push(0);
    const simplified = [
        ...simplifyArc(ring, firstArc, projectedPoints, tolerance * tolerance),
        ...simplifyArc(ring, secondArc, projectedPoints, tolerance * tolerance).slice(1),
        ...simplifyArc(ring, thirdArc, projectedPoints, tolerance * tolerance).slice(1, -1),
    ];
    const sourceWinding = Math.sign(sphericalRingSignedArea(ring.map(pointId => points[pointId])));
    const simplifiedWinding = Math.sign(sphericalRingSignedArea(simplified.map(pointId => points[pointId])));
    return sourceWinding === simplifiedWinding ? simplified : [...ring];
}

export function buildRenderLod(points, regions, tolerance = RENDER_LOD_TOLERANCE_DEGREES) {
    const renderPoints = [];
    const renderIdBySourceId = new Map();
    const renderRegions = {};
    for (const [id, region] of Object.entries(regions)) {
        const rings = region.rings.map(ring => simplifyRing(points, ring, tolerance).map(sourceId => {
            if (!renderIdBySourceId.has(sourceId)) {
                renderIdBySourceId.set(sourceId, renderPoints.length);
                renderPoints.push(points[sourceId]);
            }
            return renderIdBySourceId.get(sourceId);
        }));
        renderRegions[id] = {...region, rings};
    }
    return {points: renderPoints, regions: renderRegions};
}