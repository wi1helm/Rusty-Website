import assert from "node:assert/strict";
import test from "node:test";
import * as geo from "d3-geo";
import {createGlobeProjection} from "./projection.js";

test("orthographic projection round-trips visible geographic coordinates", () => {
    const globe = createGlobeProjection(geo, {
        center: [15, 62],
        zoom: 4,
        width: 640,
        height: 480,
    });
    const coordinate = [17.638, 59.329];
    const projected = globe.project(coordinate);
    const restored = globe.invert(projected);

    assert.ok(projected);
    assert.ok(Math.abs(restored[0] - coordinate[0]) < 1e-9);
    assert.ok(Math.abs(restored[1] - coordinate[1]) < 1e-9);
});

test("orthographic projection rejects the hidden hemisphere and off-globe pixels", () => {
    const globe = createGlobeProjection(geo, {
        center: [0, 0],
        zoom: 1.5,
        width: 500,
        height: 500,
    });

    assert.equal(globe.project([180, 0]), null);
    assert.equal(globe.invert([0, 0]), null);
    assert.ok(globe.project([0, 0]));
    assert.deepEqual(globe.invert([250, 250]), [0, 0]);
});

test("zoom increases scale while keeping the orthographic visible cap bounded to the viewport", () => {
    const overview = createGlobeProjection(geo, {
        center: [0, 0], zoom: 1.5, width: 400, height: 400,
    });
    const closeup = createGlobeProjection(geo, {
        center: [0, 0], zoom: 5.5, width: 400, height: 400,
    });

    assert.equal(closeup.scale, overview.scale * 16);
    assert.ok(closeup.clipAngle < overview.clipAngle);
    assert.ok(closeup.invert([200, 200]));
});