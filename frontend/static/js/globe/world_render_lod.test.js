import assert from "node:assert/strict";
import test from "node:test";
import {buildRenderLod, simplifyRing} from "../../../../scripts/earth/world-render-lod.mjs";

test("render LOD uses fewer original point references as tolerance grows and keeps every ring", () => {
    const points = [
        [0, 0], [1, 0.02], [2, 0], [3, 0.02], [4, 0], [4, 1],
        [3, 1.02], [2, 1], [1, 1.02], [0, 1],
    ];
    const regions = {jorden: {parent: null, rings: [[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]]}};
    const detailed = simplifyRing(points, regions.jorden.rings[0], 0.001);
    const coarse = simplifyRing(points, regions.jorden.rings[0], 0.1);
    const lod = buildRenderLod(points, regions, 0.1);

    assert.ok(coarse.length <= detailed.length);
    assert.ok(coarse.length >= 3);
    assert.equal(lod.regions.jorden.rings.length, regions.jorden.rings.length);
    assert.ok(lod.points.every(point => points.includes(point)));
});

test("render LOD unwraps antimeridian-crossing rings without changing source points", () => {
    const points = [[179.8, 10], [-179.9, 10], [-179.7, 10.02], [-179.6, 10.2], [179.7, 10.2]];
    const ring = [0, 1, 2, 3, 4];
    const source = points.map(point => [...point]);
    const simplified = simplifyRing(points, ring, 0.05);

    assert.ok(simplified.length >= 3);
    assert.deepEqual(points, source);
    assert.ok(simplified.every(pointId => ring.includes(pointId)));
});