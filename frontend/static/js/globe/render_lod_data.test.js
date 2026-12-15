import assert from "node:assert/strict";
import test from "node:test";
import * as geo from "d3-geo";
import {geometryForD3} from "./d3_geometry.js";
import {sphericalRingSignedArea} from "./drawing_geometry.js";
import {points as sourceWorldPoints} from "./world_points.js";
import {regions as sourceWorldRegions} from "./world_regions.js";
import {points as renderWorldPoints, regions as renderWorldRegions} from "./world_render_lod.js";
import {points as sourceLandscapePoints} from "./landscape_points.js";
import {regions as sourceLandscapeRegions} from "./landscape_regions.js";
import {points as renderLandscapePoints, regions as renderLandscapeRegions} from "./landscape_render_lod.js";

function assertDerivedGeometry(sourcePoints, sourceRegions, renderPoints, renderRegions) {
    const sourceCoordinates = new Set(sourcePoints.map(point => JSON.stringify(point)));
    assert.ok(renderPoints.every(point => sourceCoordinates.has(JSON.stringify(point))));
    assert.deepEqual(Object.keys(renderRegions).sort(), Object.keys(sourceRegions).sort());
    for (const [id, sourceRegion] of Object.entries(sourceRegions)) {
        assert.equal(renderRegions[id].rings.length, sourceRegion.rings.length);
        assert.ok(renderRegions[id].rings.every(ring => ring.length >= 3));
        for (let index = 0; index < sourceRegion.rings.length; index++) {
            const sourceWinding = Math.sign(sphericalRingSignedArea(
                sourceRegion.rings[index].map(pointId => sourcePoints[pointId]),
            ));
            const renderWinding = Math.sign(sphericalRingSignedArea(
                renderRegions[id].rings[index].map(pointId => renderPoints[pointId]),
            ));
            assert.equal(renderWinding, sourceWinding, `${id} ring ${index} should preserve source winding`);
        }
    }
}

test("generated world display LOD keeps source coordinates and reduces global outline points", () => {
    assertDerivedGeometry(sourceWorldPoints, sourceWorldRegions, renderWorldPoints, renderWorldRegions);
    assert.ok(renderWorldPoints.length < sourceWorldPoints.length / 5);
});

test("generated world display LOD preserves the Antarctic land interior", () => {
    const sourceRings = sourceWorldRegions.jorden.rings;
    const antarcticaIndex = sourceRings.findIndex(ring => {
        const coordinates = ring.map(pointId => sourceWorldPoints[pointId]);
        const geometry = geometryForD3({
            type: "Polygon",
            coordinates: [[...coordinates, coordinates[0]]],
        });
        return geo.geoContains(geometry, [0, -89]);
    });
    assert.notEqual(antarcticaIndex, -1, "source land data should contain Antarctica");

    const renderRing = renderWorldRegions.jorden.rings[antarcticaIndex];
    const renderCoordinates = renderRing.map(pointId => renderWorldPoints[pointId]);
    const renderGeometry = geometryForD3({
        type: "Polygon",
        coordinates: [[...renderCoordinates, renderCoordinates[0]]],
    });

    assert.ok(geo.geoContains(renderGeometry, [0, -89]), "simplified land should still contain the South Pole");
    assert.ok(!geo.geoContains(renderGeometry, [0, 89]), "simplified Antarctica must not become the world complement");
    assert.ok(geo.geoArea(renderGeometry) < 2 * Math.PI, "simplified Antarctica should remain the smaller spherical polygon");
});

test("generated landscape display LOD keeps all source regions and exact source vertices", () => {
    assertDerivedGeometry(sourceLandscapePoints, sourceLandscapeRegions, renderLandscapePoints, renderLandscapeRegions);
    assert.equal(Object.keys(renderLandscapeRegions).length, 25);
    assert.ok(renderLandscapePoints.length < sourceLandscapePoints.length / 10);
});