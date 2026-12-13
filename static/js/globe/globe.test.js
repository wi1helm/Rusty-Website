import assert from "node:assert/strict";
import test from "node:test";
import { regionToGeometry } from "./globe.js";
import { points } from "./world-points.js";
import { regions } from "./world-regions.js";

const MAX_MERCATOR_LATITUDE = 85.0511;

test("polar root geometry stays inside the GeoJSON source latitude range", () => {
    const antarctica = regionToGeometry(points, regions.jorden).coordinates[0][0];
    const minimumLatitude = antarctica.reduce((minimum, [, latitude]) => Math.min(minimum, latitude), 90);

    assert.equal(minimumLatitude, -MAX_MERCATOR_LATITUDE);
    assert.equal(antarctica[0][0], antarctica.at(-1)[0]);
    assert.equal(antarctica[0][1], antarctica.at(-1)[1]);
});