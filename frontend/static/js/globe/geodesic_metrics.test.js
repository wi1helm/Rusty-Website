import assert from "node:assert/strict";
import test from "node:test";
import * as geo from "d3-geo";
import {geodesicAreaSquareMeters, geodesicDistanceMeters, containsGeographicPoint} from "./geodesic_metrics.js";
import {geographicSegmentsIntersect} from "./drawing_geometry.js";

test("geodesic distance uses Earth-surface arc length rather than screen distance", () => {
    const distance = geodesicDistanceMeters(geo, [0, 0], [1, 0]);
    assert.ok(Math.abs(distance - 111_195.08) < 1);
});

test("geodesic area and containment use the spherical GeoJSON geometry", () => {
    const square = {
        type: "Polygon",
        coordinates: [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]],
    };

    const area = geodesicAreaSquareMeters(geo, square);
    assert.ok(area > 12_000_000_000 && area < 13_000_000_000);
    assert.equal(containsGeographicPoint(geo, square, [0.5, 0.5]), true);
    assert.equal(containsGeographicPoint(geo, square, [2, 2]), false);
});

test("geodesic segment intersection works across the antimeridian", () => {
    assert.equal(geographicSegmentsIntersect([179, 0], [-179, 0], [180, -1], [180, 1]), true);
    assert.equal(geographicSegmentsIntersect([10, 0], [11, 0], [10, 1], [11, 1]), false);
});