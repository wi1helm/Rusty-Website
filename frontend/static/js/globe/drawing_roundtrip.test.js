import assert from "node:assert/strict";
import test from "node:test";
import * as geo from "d3-geo";
import {createAreaState, traceToPolygon} from "./drawing_geometry.js";
import {createGlobeProjection} from "./projection.js";

test("drawn geographic polygon survives rotation, zoom, serialization, and reopening", () => {
    const sourceCoordinates = [[17.6, 59.3], [17.7, 59.3], [17.7, 59.36]];
    const drawingProjection = createGlobeProjection(geo, {
        center: [17.64, 59.33], zoom: 4, width: 640, height: 480,
    });
    const screenTrace = sourceCoordinates.map((coordinate) => drawingProjection.project(coordinate));
    assert.ok(screenTrace.every(Boolean));
    const geographicTrace = screenTrace.map((point) => drawingProjection.invert(point));
    const drawn = traceToPolygon(geographicTrace);
    assert.ok(drawn);

    const areaState = createAreaState();
    assert.equal(areaState.set(drawn.geometry), true);
    const savedJson = JSON.stringify(areaState.get());
    const reopened = createAreaState(JSON.parse(savedJson));
    const beforeViewChange = reopened.get();
    const nextProjection = createGlobeProjection(geo, {
        center: [17.8, 59.45], zoom: 7, width: 640, height: 480,
    });
    const reopenedTrace = beforeViewChange.coordinates[0].slice(0, -1);
    const reprojected = reopenedTrace.map((coordinate) => nextProjection.project(coordinate));
    const restoredAgain = reprojected.map((point) => nextProjection.invert(point));

    assert.ok(restoredAgain.every(Boolean));
    assert.deepEqual(reopened.get(), beforeViewChange);
    for (let index = 0; index < reopenedTrace.length; index++) {
        assert.ok(Math.abs(restoredAgain[index][0] - reopenedTrace[index][0]) < 1e-9);
        assert.ok(Math.abs(restoredAgain[index][1] - reopenedTrace[index][1]) < 1e-9);
    }
});