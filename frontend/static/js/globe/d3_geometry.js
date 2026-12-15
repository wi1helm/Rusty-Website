import {sphericalRingSignedArea} from "./drawing_geometry.js";

function d3Ring(ring, isExterior) {
    const coordinates = ring.slice(0, -1);
    const signedArea = sphericalRingSignedArea(coordinates);
    if ((isExterior && signedArea < 0) || (!isExterior && signedArea > 0)) coordinates.reverse();
    return [...coordinates, coordinates[0]];
}

export function geometryForD3(geometry) {
    if (!geometry || !["Polygon", "MultiPolygon"].includes(geometry.type)) return geometry;
    const polygons = geometry.type === "Polygon" ? [geometry.coordinates] : geometry.coordinates;
    const coordinates = polygons.map(polygon => polygon.map((ring, index) => d3Ring(ring, index === 0)));
    return geometry.type === "Polygon"
        ? {...geometry, coordinates: coordinates[0]}
        : {...geometry, coordinates};
}