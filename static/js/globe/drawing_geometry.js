function sameCoordinate(left, right) {
    return left[0] === right[0] && left[1] === right[1];
}

function orientation(a, b, c) {
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
}

function liesOnSegment(point, start, end, epsilon) {
    return point[0] >= Math.min(start[0], end[0]) - epsilon
        && point[0] <= Math.max(start[0], end[0]) + epsilon
        && point[1] >= Math.min(start[1], end[1]) - epsilon
        && point[1] <= Math.max(start[1], end[1]) + epsilon;
}

function segmentsIntersect(a, b, c, d) {
    const epsilon = 1e-10;
    const abC = orientation(a, b, c);
    const abD = orientation(a, b, d);
    const cdA = orientation(c, d, a);
    const cdB = orientation(c, d, b);

    if (((abC > epsilon && abD < -epsilon) || (abC < -epsilon && abD > epsilon))
        && ((cdA > epsilon && cdB < -epsilon) || (cdA < -epsilon && cdB > epsilon))) return true;
    if (Math.abs(abC) <= epsilon && liesOnSegment(c, a, b, epsilon)) return true;
    if (Math.abs(abD) <= epsilon && liesOnSegment(d, a, b, epsilon)) return true;
    if (Math.abs(cdA) <= epsilon && liesOnSegment(a, c, d, epsilon)) return true;
    return Math.abs(cdB) <= epsilon && liesOnSegment(b, c, d, epsilon);
}

function hasSelfIntersections(ring) {
    for (let first = 0; first < ring.length; first++) {
        const firstEnd = (first + 1) % ring.length;
        for (let second = first + 1; second < ring.length; second++) {
            const secondEnd = (second + 1) % ring.length;
            if (first === second || firstEnd === second || secondEnd === first) continue;
            if (segmentsIntersect(ring[first], ring[firstEnd], ring[second], ring[secondEnd])) return true;
        }
    }
    return false;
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

    let doubleArea = 0;
    for (let index = 0; index < unwrappedPoints.length; index++) {
        const current = unwrappedPoints[index];
        const next = unwrappedPoints[(index + 1) % unwrappedPoints.length];
        doubleArea += current[0] * next[1] - next[0] * current[1];
    }
    if (Math.abs(doubleArea) <= 1e-12 || hasSelfIntersections(unwrappedPoints)) return null;

    const orientedPoints = doubleArea < 0 ? [...points].reverse() : points;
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

function copyPolygon(geometry) {
    if (!geometry) return null;
    return {
        type: 'Polygon',
        coordinates: geometry.coordinates.map(ring => ring.map(coordinate => [...coordinate])),
    };
}

export function createAreaState(initialArea = null) {
    let area = polygonToFeature(initialArea)?.geometry ?? null;

    return {
        get: () => copyPolygon(area),
        set: geometry => {
            const feature = polygonToFeature(geometry);
            if (!feature) return false;
            area = feature.geometry;
            return true;
        },
        clear: () => {
            area = null;
        },
    };
}