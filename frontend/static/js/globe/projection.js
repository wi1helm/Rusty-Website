import {MAX_GLOBE_ZOOM, MIN_GLOBE_ZOOM} from "./view_state.js";

const DEGREES_PER_RADIAN = 180 / Math.PI;
const RADIANS_PER_DEGREE = Math.PI / 180;

export function clampGlobeZoom(zoom) {
    return Math.max(MIN_GLOBE_ZOOM, Math.min(MAX_GLOBE_ZOOM, zoom));
}

export function createGlobeProjection(geo, {center, zoom, width, height, precision = 0.5}) {
    const scale = Math.max(1, Math.min(width, height) * 0.46)
        * 2 ** (clampGlobeZoom(zoom) - MIN_GLOBE_ZOOM);
    const viewportRadius = Math.hypot(width / 2, height / 2);
    const clipAngle = Math.min(90, Math.asin(Math.min(1, viewportRadius / scale)) * DEGREES_PER_RADIAN);
    const projection = geo.geoOrthographic()
        .rotate([-center[0], -center[1], 0])
        .translate([width / 2, height / 2])
        .scale(scale)
        .clipAngle(Math.max(0.001, clipAngle))
        .precision(precision);
    const path = geo.geoPath(projection);
    const visibleRadius = Math.max(0.001, clipAngle) * RADIANS_PER_DEGREE;

    return {
        projection,
        path,
        scale,
        clipAngle,
        project(coordinate) {
            if (geo.geoDistance(center, coordinate) > visibleRadius + 1e-10) return null;
            const point = projection(coordinate);
            return point?.every(Number.isFinite) ? point : null;
        },
        invert(point) {
            const projectedRadius = Math.hypot(point[0] - width / 2, point[1] - height / 2);
            const clipRadius = scale * Math.sin(visibleRadius);
            if (projectedRadius > clipRadius + 1e-8) return null;
            const coordinate = projection.invert(point);
            if (!coordinate?.every(Number.isFinite)
                || geo.geoDistance(center, coordinate) > visibleRadius + 1e-10) return null;
            return coordinate;
        },
    };
}