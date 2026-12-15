import {geometryForD3} from "./d3_geometry.js";

export const EARTH_MEAN_RADIUS_METERS = 6_371_008.8;

export function geodesicDistanceMeters(geo, start, end) {
    return geo.geoDistance(start, end) * EARTH_MEAN_RADIUS_METERS;
}

export function geodesicAreaSquareMeters(geo, geometry) {
    return geo.geoArea(geometryForD3(geometry)) * EARTH_MEAN_RADIUS_METERS ** 2;
}

export function containsGeographicPoint(geo, geometry, coordinate) {
    return geo.geoContains(geometryForD3(geometry), coordinate);
}