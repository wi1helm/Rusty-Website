import assert from "node:assert/strict";
import test from "node:test";
import {regionToGeometry} from "./region_geometry.js";

test("region geometry keeps the source longitude/latitude vertices and closes each polygon", () => {
    const points = [
        [179.125, 88.75],
        [-179.875, 88.75],
        [-179.875, 90],
        [179.125, 90],
        [20, 59],
        [21, 59],
        [21, 60],
    ];
    const geometry = regionToGeometry(points, {rings: [[0, 1, 2, 3], [4, 5, 6]]});

    assert.equal(geometry.type, "MultiPolygon");
    assert.equal(geometry.coordinates.length, 2);
    for (const polygon of geometry.coordinates) {
        const ring = polygon[0];
        assert.deepEqual(ring[0], ring.at(-1));
    }
    const savedVertices = geometry.coordinates.flat(2);
    assert.ok(savedVertices.some(([longitude, latitude]) => longitude === 179.125 && latitude === 88.75));
    assert.ok(savedVertices.some(([longitude, latitude]) => longitude === -179.875 && latitude === 90));
    assert.equal(geometry.coordinates[0][0].length, 5);
});