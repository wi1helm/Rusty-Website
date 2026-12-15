import {sphericalRingSignedArea} from "./drawing_geometry.js";

export function regionToGeometry(points, region) {
    return {
        type: "MultiPolygon",
        coordinates: region.rings.map((ring) => {
            const coordinates = ring.map((pointId) => points[pointId]);
            if (sphericalRingSignedArea(coordinates) > 0) coordinates.reverse();
            return [[...coordinates, coordinates[0]]];
        }),
    };
}