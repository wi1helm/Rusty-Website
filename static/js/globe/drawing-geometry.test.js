import assert from "node:assert/strict";
import test from "node:test";
import { createAreaState, polygonToFeature, traceToPolygon, unwrapLongitudes } from "./drawing-geometry.js";

const triangle = [[0, 0], [4, 0], [2, 3]];

test("traceToPolygon closes valid traces as GeoJSON polygons", () => {
    const polygon = traceToPolygon(triangle);

    assert.equal(polygon.type, "Feature");
    assert.equal(polygon.geometry.type, "Polygon");
    assert.deepEqual(polygon.geometry.coordinates[0], [...triangle, triangle[0]]);
});

test("traceToPolygon accepts a trace with a repeated closing coordinate", () => {
    const polygon = traceToPolygon([...triangle, triangle[0]]);

    assert.deepEqual(polygon.geometry.coordinates[0], [...triangle, triangle[0]]);
});

test("traceToPolygon rejects fewer than three distinct vertices", () => {
    assert.equal(traceToPolygon([[0, 0], [4, 0], [0, 0]]), null);
});

test("traceToPolygon rejects zero-area traces", () => {
    assert.equal(traceToPolygon([[0, 0], [1, 0], [2, 0]]), null);
});

test("traceToPolygon rejects self-intersecting traces", () => {
    assert.equal(traceToPolygon([[0, 0], [4, 4], [0, 4], [3, 0]]), null);
});

test("traceToPolygon rejects non-finite coordinates", () => {
    assert.equal(traceToPolygon([[0, 0], [1, 0], [Number.NaN, 1]]), null);
});

test("traceToPolygon rejects coordinates outside longitude and latitude bounds", () => {
    assert.equal(traceToPolygon([[0, 0], [181, 0], [1, 1]]), null);
});

test("traceToPolygon accepts a valid polygon crossing the antimeridian", () => {
    const ring = [[179, 0], [-179, 0], [-179, 2], [179, 2]];
    const polygon = traceToPolygon(ring);

    assert.deepEqual(unwrapLongitudes(polygon.geometry.coordinates[0].slice(0, -1)), [
        [179, 0], [181, 0], [181, 2], [179, 2],
    ]);
    assert.deepEqual(polygon.geometry.coordinates[0][0], polygon.geometry.coordinates[0].at(-1));
});

test("traceToPolygon normalizes exterior winding regardless of drawing direction", () => {
    const polygon = traceToPolygon([...triangle].reverse());
    const ring = unwrapLongitudes(polygon.geometry.coordinates[0].slice(0, -1));
    const doubleArea = ring.reduce((area, point, index) => {
        const next = ring[(index + 1) % ring.length];
        return area + point[0] * next[1] - next[0] * point[1];
    }, 0);

    assert.ok(doubleArea > 0);
});

test("traceToPolygon detects self-intersections after unwrapping the antimeridian", () => {
    assert.equal(traceToPolygon([[179, 0], [-179, 2], [179, 2], [-179, 0]]), null);
});

test("polygonToFeature restores a saved GeoJSON polygon as a closed overlay", () => {
    const geometry = { type: "Polygon", coordinates: [[...triangle, triangle[0]]] };

    assert.deepEqual(polygonToFeature(geometry), {
        type: "Feature",
        properties: {},
        geometry,
    });
});

test("polygonToFeature rejects unsupported or invalid polygon geometry", () => {
    assert.equal(polygonToFeature({ type: "MultiPolygon", coordinates: [] }), null);
    assert.equal(polygonToFeature({ type: "Polygon", coordinates: [triangle] }), null);
});

test("createAreaState restores and replaces the selected polygon", () => {
    const initialArea = { type: "Polygon", coordinates: [[...triangle, triangle[0]]] };
    const replacement = { type: "Polygon", coordinates: [[[10, 10], [14, 10], [12, 13], [10, 10]]] };
    const area = createAreaState(initialArea);

    assert.deepEqual(area.get(), initialArea);
    assert.equal(area.set(replacement), true);
    assert.deepEqual(area.get(), replacement);
    assert.equal(area.set({ type: "Polygon", coordinates: [] }), false);
    assert.deepEqual(area.get(), replacement);
    area.clear();
    assert.equal(area.get(), null);
});