function sameCoordinate(left, right) {
    return left[0] === right[0] && left[1] === right[1];
}

const RADIANS_PER_DEGREE = Math.PI / 180;
const DEGREES_PER_RADIAN = 180 / Math.PI;

function vectorFor([longitude, latitude]) {
    const lon = longitude * RADIANS_PER_DEGREE;
    const lat = latitude * RADIANS_PER_DEGREE;
    const radius = Math.cos(lat);
    return [radius * Math.cos(lon), radius * Math.sin(lon), Math.sin(lat)];
}

function cross(left, right) {
    return [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ];
}

function dot(left, right) {
    return left[0] * right[0] + left[1] * right[1] + left[2] * right[2];
}

function angularDistance(left, right) {
    return Math.atan2(Math.hypot(...cross(left, right)), dot(left, right));
}

function pointOnArc(point, start, end) {
    const length = angularDistance(start, end);
    return angularDistance(start, point) + angularDistance(point, end) <= length + 1e-9;
}

function segmentsIntersect(a, b, c, d) {
    const first = [vectorFor(a), vectorFor(b)];
    const second = [vectorFor(c), vectorFor(d)];
    const firstNormal = cross(first[0], first[1]);
    const secondNormal = cross(second[0], second[1]);
    const intersections = cross(firstNormal, secondNormal);
    const intersectionLength = Math.hypot(...intersections);
    if (Math.hypot(...firstNormal) < 1e-12 || Math.hypot(...secondNormal) < 1e-12) return true;
    if (intersectionLength < 1e-12) {
        return pointOnArc(first[0], second[0], second[1])
            || pointOnArc(first[1], second[0], second[1])
            || pointOnArc(second[0], first[0], first[1])
            || pointOnArc(second[1], first[0], first[1]);
    }
    const intersection = intersections.map(value => value / intersectionLength);
    const opposite = intersection.map(value => -value);
    return [intersection, opposite].some(point => pointOnArc(point, ...first) && pointOnArc(point, ...second));
}

export function geographicSegmentsIntersect(startA, endA, startB, endB) {
    return segmentsIntersect(startA, endA, startB, endB);
}

const MAX_INTERSECTION_CANDIDATES = 2_000_000;

function hasIntersections(rings) {
    const segments = [];
    for (let ringId = 0; ringId < rings.length; ringId++) {
        const ring = rings[ringId];
        for (let index = 0; index < ring.length; index++) {
            const start = ring[index];
            const end = ring[(index + 1) % ring.length];
            const segmentLength = angularDistance(vectorFor(start), vectorFor(end)) * DEGREES_PER_RADIAN;
            const maximumLatitude = Math.min(90, Math.max(Math.abs(start[1]), Math.abs(end[1])) + segmentLength);
            const longitudeMargin = maximumLatitude >= 89.999999
                ? 180
                : segmentLength / Math.max(0.000001, Math.cos(maximumLatitude * RADIANS_PER_DEGREE)) * 1.01;
            segments.push({
                ringId,
                index,
                ringLength: ring.length,
                start,
                end,
                minX: Math.min(start[0], end[0]) - longitudeMargin,
                maxX: Math.max(start[0], end[0]) + longitudeMargin,
                minY: Math.max(-90, Math.min(start[1], end[1]) - segmentLength),
                maxY: Math.min(90, Math.max(start[1], end[1]) + segmentLength),
            });
        }
    }

    segments.sort((left, right) => left.minX - right.minX);
    let comparisons = 0;
    for (let first = 0; first < segments.length; first++) {
        const left = segments[first];
        for (let second = first + 1; second < segments.length && segments[second].minX <= left.maxX; second++) {
            const right = segments[second];
            if (left.ringId === right.ringId) {
                const indexDifference = Math.abs(left.index - right.index);
                if (indexDifference === 1 || indexDifference === left.ringLength - 1) continue;
            }
            if (++comparisons > MAX_INTERSECTION_CANDIDATES) return true;
            if (right.maxY < left.minY || left.maxY < right.minY) continue;
            if (segmentsIntersect(left.start, left.end, right.start, right.end)) return true;
        }
    }
    return false;
}

function validLocationRing(ring) {
    if (!Array.isArray(ring) || ring.length < 4) return null;
    const points = ring.slice(0, -1);
    if (ring.some(coordinate => !Array.isArray(coordinate) || coordinate.length !== 2
        || !coordinate.every(Number.isFinite)
        || coordinate[0] < -180 || coordinate[0] > 180
        || coordinate[1] < -90 || coordinate[1] > 90)) return null;
    if (!sameCoordinate(ring[0], ring.at(-1))) return null;
    if (new Set(points.map(([longitude, latitude]) => `${longitude},${latitude}`)).size < 3) return null;
    const unwrapped = unwrapLongitudes(points);
    const closingLongitude = unwrapped[0][0]
        + 360 * Math.round((unwrapped.at(-1)[0] - unwrapped[0][0]) / 360);
    if (Math.abs(closingLongitude - unwrapped.at(-1)[0]) > 180
        || Math.abs(closingLongitude - unwrapped[0][0]) > 1e-10) return null;
    if (Math.abs(sphericalRingSignedArea(unwrapped)) <= 1e-20) return null;
    return unwrapped;
}

function pointInRing(point, ring) {
    const pointVector = vectorFor(point);
    let winding = 0;
    for (let index = 0; index < ring.length; index++) {
        const start = vectorFor(ring[index]);
        const end = vectorFor(ring[(index + 1) % ring.length]);
        const startDot = dot(pointVector, start);
        const endDot = dot(pointVector, end);
        const projectedStart = start.map((value, axis) => value - pointVector[axis] * startDot);
        const projectedEnd = end.map((value, axis) => value - pointVector[axis] * endDot);
        const startLength = Math.hypot(...projectedStart);
        const endLength = Math.hypot(...projectedEnd);
        if (startLength < 1e-12 || endLength < 1e-12) return true;
        const crossProduct = cross(projectedStart, projectedEnd);
        winding += Math.atan2(dot(pointVector, crossProduct), dot(projectedStart, projectedEnd));
    }
    return Math.abs(winding) > Math.PI;
}

export function unwrapLongitudes(points) {
    const unwrapped = [];
    for (const [longitude, latitude] of points) {
        let adjustedLongitude = longitude;
        const previousLongitude = unwrapped[unwrapped.length - 1]?.[0];
        if (previousLongitude !== undefined) {
            while (adjustedLongitude - previousLongitude > 180) adjustedLongitude -= 360;
            while (adjustedLongitude - previousLongitude < -180) adjustedLongitude += 360;
        }
        unwrapped.push([adjustedLongitude, latitude]);
    }
    return unwrapped;
}

export function sphericalRingSignedArea(points) {
    if (!Array.isArray(points) || points.length < 3) return 0;
    const unwrapped = unwrapLongitudes(points);
    return unwrapped.reduce((area, current, index) => {
        const next = unwrapped[(index + 1) % unwrapped.length];
        return area + (next[0] - current[0]) * RADIANS_PER_DEGREE
            * (2 + Math.sin(current[1] * RADIANS_PER_DEGREE) + Math.sin(next[1] * RADIANS_PER_DEGREE));
    }, 0) / 2;
}

export function traceToPolygon(vertices) {
    if (!Array.isArray(vertices)) return null;

    const points = [];
    for (const coordinate of vertices) {
        if (!Array.isArray(coordinate) || coordinate.length !== 2
            || !coordinate.every(Number.isFinite)
            || coordinate[0] < -180 || coordinate[0] > 180
            || coordinate[1] < -90 || coordinate[1] > 90) return null;
        const point = [coordinate[0], coordinate[1]];
        if (!points.length || !sameCoordinate(points[points.length - 1], point)) points.push(point);
    }

    while (points.length > 1 && sameCoordinate(points[0], points[points.length - 1])) points.pop();
    if (new Set(points.map(([longitude, latitude]) => `${longitude},${latitude}`)).size < 3) return null;
    const unwrappedPoints = unwrapLongitudes(points);
    const closingLongitude = unwrappedPoints[0][0]
        + 360 * Math.round((unwrappedPoints.at(-1)[0] - unwrappedPoints[0][0]) / 360);
    if (Math.abs(closingLongitude - unwrappedPoints.at(-1)[0]) > 180
        || Math.abs(closingLongitude - unwrappedPoints[0][0]) > 1e-10) return null;

    const sphericalArea = sphericalRingSignedArea(unwrappedPoints);
    let planarArea = 0;
    for (let index = 0; index < unwrappedPoints.length; index++) {
        const current = unwrappedPoints[index];
        const next = unwrappedPoints[(index + 1) % unwrappedPoints.length];
        planarArea += current[0] * next[1] - next[0] * current[1];
    }
    if (Math.abs(sphericalArea) <= 1e-20 || hasIntersections([unwrappedPoints])) return null;

    const orientedPoints = planarArea < 0 ? [...points].reverse() : points;
    const ring = [...orientedPoints, [...orientedPoints[0]]];
    return {
        type: 'Feature',
        properties: {},
        geometry: {type: 'Polygon', coordinates: [ring]},
    };
}

export function polygonToFeature(geometry) {
    if (geometry?.type !== 'Polygon' || !Array.isArray(geometry.coordinates)
        || geometry.coordinates.length !== 1) return null;
    const ring = geometry.coordinates[0];
    if (!Array.isArray(ring) || ring.length < 4 || !sameCoordinate(ring[0], ring[ring.length - 1])) return null;
    return traceToPolygon(ring);
}

export function multiPolygonToFeature(geometry) {
    if (geometry?.type !== "MultiPolygon" || !Array.isArray(geometry.coordinates)
        || geometry.coordinates.length < 1 || geometry.coordinates.length > 128) return null;
    const polygons = [];
    const unwrappedRings = [];
    let totalVertices = 0;
    for (const polygon of geometry.coordinates) {
        if (!Array.isArray(polygon) || polygon.length !== 1) return null;
        const ring = polygon[0];
        const unwrapped = validLocationRing(ring);
        if (!unwrapped) return null;
        totalVertices += ring.length - 1;
        if (totalVertices > 20_000) return null;
        polygons.push([ring.map(coordinate => [...coordinate])]);
        unwrappedRings.push(unwrapped);
    }
    const referenceLongitude = unwrappedRings[0][0][0];
    const alignedRings = unwrappedRings.map(ring => {
        const shift = 360 * Math.round((referenceLongitude - ring[0][0]) / 360);
        return shift ? ring.map(([longitude, latitude]) => [longitude + shift, latitude]) : ring;
    });
    if (hasIntersections(alignedRings)) return null;
    for (let first = 0; first < alignedRings.length; first++) {
        for (let second = first + 1; second < alignedRings.length; second++) {
            if (pointInRing(alignedRings[first][0], alignedRings[second])
                || pointInRing(alignedRings[second][0], alignedRings[first])) return null;
        }
    }
    return {type: "Feature", properties: {}, geometry: {type: "MultiPolygon", coordinates: polygons}};
}

export function locationToFeature(geometry) {
    return polygonToFeature(geometry) ?? multiPolygonToFeature(geometry);
}

function copyGeometry(geometry) {
    if (!geometry) return null;
    return {
        type: geometry.type,
        coordinates: copyNestedArray(geometry.coordinates),
    };
}

function copyNestedArray(value) {
    return Array.isArray(value) ? value.map(copyNestedArray) : value;
}

export function createAreaState(initialArea = null) {
    let area = locationToFeature(initialArea)?.geometry ?? null;

    return {
        get: () => copyGeometry(area),
        set: geometry => {
            const feature = locationToFeature(geometry);
            if (!feature) return false;
            area = feature.geometry;
            return true;
        },
        clear: () => {
            area = null;
        },
    };
}