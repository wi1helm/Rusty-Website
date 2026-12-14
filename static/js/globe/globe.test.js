import assert from "node:assert/strict";
import test from "node:test";
import { createGlobeWheelAction, regionToGeometry } from "./globe.js";
import {WheelZoomCooldown} from "./wheel_zoom.js";
import { points } from "./world_points.js";
import { regions } from "./world_regions.js";

const MAX_MERCATOR_LATITUDE = 85.0511;

function wheelEvent(options = {}) {
    return {
        deltaY: 40,
        deltaMode: 0,
        clientX: 30,
        clientY: 50,
        ctrlKey: false,
        metaKey: false,
        defaultPrevented: false,
        preventDefault() {
            this.defaultPrevented = true;
        },
        stopPropagation() {
            this.propagationStopped = true;
        },
        ...options,
    };
}

test("polar root geometry stays inside the GeoJSON source latitude range", () => {
    const antarctica = regionToGeometry(points, regions.jorden).coordinates[0][0];
    const minimumLatitude = antarctica.reduce((minimum, [, latitude]) => Math.min(minimum, latitude), 90);

    assert.equal(minimumLatitude, -MAX_MERCATOR_LATITUDE);
    assert.equal(antarctica[0][0], antarctica.at(-1)[0]);
    assert.equal(antarctica[0][1], antarctica.at(-1)[1]);
});

test("the globe wheel action waits after page scrolling and preserves browser zoom", () => {
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
    };
    const zooms = [];
    const map = {
        unproject: point => ({lng: point[0], lat: point[1]}),
        project: () => ({x: 20, y: 30}),
        getZoom: () => 4,
        zoomTo: (...args) => zooms.push(args),
    };
    let time = 1000;
    const zoomCooldown = new WheelZoomCooldown({clock: () => time});
    const handleWheel = createGlobeWheelAction({
        canvas,
        map,
        zoomCooldown,
    });

    zoomCooldown.recordPageScroll();
    const pageWheel = wheelEvent();
    handleWheel(pageWheel);
    assert.equal(pageWheel.defaultPrevented, false);
    assert.equal(zooms.length, 0);

    time += 500;
    const globeWheel = wheelEvent();
    handleWheel(globeWheel);
    assert.equal(globeWheel.defaultPrevented, true);
    assert.equal(globeWheel.propagationStopped, true);
    assert.deepEqual(zooms, [[3.84, {duration: 0, around: {lng: 20, lat: 30}}]]);

    const browserZoomWheel = wheelEvent({ctrlKey: true});
    handleWheel(browserZoomWheel);
    assert.equal(browserZoomWheel.defaultPrevented, false);
    assert.equal(zooms.length, 1);
});

test("the globe wheel action ignores points outside the globe surface", () => {
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
    };
    const zooms = [];
    const action = createGlobeWheelAction({
        canvas,
        map: {
            unproject: () => ({lng: 20, lat: 30}),
            project: () => ({x: 70, y: 50}),
            getZoom: () => 4,
            zoomTo: (...args) => zooms.push(args),
        },
        zoomCooldown: new WheelZoomCooldown(),
    });

    const event = wheelEvent();
    action(event);

    assert.equal(event.defaultPrevented, false);
    assert.equal(zooms.length, 0);
});