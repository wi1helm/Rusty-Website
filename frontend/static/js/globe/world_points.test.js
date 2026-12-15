import assert from "node:assert/strict";
import test from "node:test";
import { points } from "./world_points.js";

test("generated land data preserves coordinates beyond the Web Mercator latitude limit", () => {
    let includesPolarLand = false;
    let hasValidLatitudeBounds = true;

    for (const [, latitude] of points) {
        if (latitude < -85.0511 || latitude > 85.0511) includesPolarLand = true;
        if (latitude < -90 || latitude > 90) hasValidLatitudeBounds = false;
    }

    assert.ok(includesPolarLand);
    assert.ok(hasValidLatitudeBounds);
});

test("generated coastline retains the Natural Earth 10m point set", () => {
    assert.ok(points.length > 400_000, `Expected over 400,000 coastline points for 10m data, got ${points.length}`);
    assert.ok(points.length < 500_000, `Expected fewer than 500,000 coastline points for 10m data, got ${points.length}`);
});