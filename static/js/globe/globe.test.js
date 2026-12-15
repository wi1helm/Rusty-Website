import assert from "node:assert/strict";
import test from "node:test";
import { createGlobeWheelAction, createInteractionController, isWithinDrawingClosure, regionToGeometry } from "./globe.js";
import { createAreaState } from "./drawing_geometry.js";
import {WheelZoomCooldown} from "./wheel_zoom.js";
import { points } from "./world_points.js";
import { regions } from "./world_regions.js";

const MAX_MERCATOR_LATITUDE = 85.0511;

test("the drawing closure target is forgiving while remaining bounded", () => {
    assert.equal(isWithinDrawingClosure([47, 0], [0, 0]), true);
    assert.equal(isWithinDrawingClosure([48, 0], [0, 0]), true);
    assert.equal(isWithinDrawingClosure([49, 0], [0, 0]), false);
});

function drawingHarness() {
    const listeners = new Map();
    const capturedPointers = new Set();
    const canvas = {
        ownerDocument: {defaultView: null},
        addEventListener: (type, handler) => listeners.set(type, handler),
        removeEventListener: type => listeners.delete(type),
        getBoundingClientRect: () => ({left: 0, top: 0}),
        setPointerCapture: pointerId => capturedPointers.add(pointerId),
        hasPointerCapture: pointerId => capturedPointers.has(pointerId),
        releasePointerCapture: pointerId => capturedPointers.delete(pointerId),
    };
    const areaState = createAreaState();
    const source = {setData() {}};
    const map = {
        getCanvas: () => canvas,
        getSource: id => id === "area-drawing" ? source : null,
        unproject: ([x, y]) => ({lng: x / 10, lat: y / 10}),
        dragPan: {enable() {}, disable() {}},
        doubleClickZoom: {enable() {}, disable() {}},
        on() {},
    };
    const controller = createInteractionController(map, {
        areaState,
        navigation: false,
        drawing: true,
        toolbar: false,
        initialMode: "draw",
    });
    const dispatch = (type, x, y) => listeners.get(type)?.({
        type,
        pointerId: 1,
        button: 0,
        clientX: x,
        clientY: y,
        preventDefault() {},
        stopPropagation() {},
    });

    return {areaState, capturedPointers, controller, dispatch};
}

test("releasing before closure discards the entire in-progress trace", () => {
    const {controller, dispatch} = drawingHarness();

    dispatch("pointerdown", 100, 100);
    dispatch("pointermove", 150, 100);
    dispatch("pointermove", 150, 150);
    dispatch("pointerup", 220, 200);

    assert.deepEqual(controller.features(), []);
});

test("moving into the expanded closure target completes the area before release", () => {
    const {areaState, capturedPointers, controller, dispatch} = drawingHarness();

    dispatch("pointerdown", 100, 100);
    dispatch("pointermove", 160, 100);
    dispatch("pointermove", 160, 160);
    dispatch("pointermove", 133, 133);

    assert.equal(areaState.get()?.type, "Polygon");
    assert.equal(capturedPointers.has(1), false);
    assert.equal(controller.features().length, 1);
    dispatch("pointerup", 133, 133);
    assert.equal(areaState.get()?.type, "Polygon");
});

test("movement within 45 degrees of the start direction completes the area", () => {
    const {areaState, dispatch} = drawingHarness();

    dispatch("pointerdown", 100, 100);
    dispatch("pointermove", 160, 100);
    dispatch("pointermove", 160, 160);
    dispatch("pointermove", 130, 120);

    assert.equal(areaState.get()?.type, "Polygon");
});

test("moving away from the start inside the closure radius does not complete the area", () => {
    const {areaState, capturedPointers, dispatch} = drawingHarness();

    dispatch("pointerdown", 100, 100);
    dispatch("pointermove", 110, 100);
    dispatch("pointermove", 110, 110);
    dispatch("pointermove", 115, 115);

    assert.equal(areaState.get(), null);
    assert.equal(capturedPointers.has(1), true);
});

test("movement more than 45 degrees from the start direction does not complete the area", () => {
    const {areaState, capturedPointers, dispatch} = drawingHarness();

    dispatch("pointerdown", 100, 100);
    dispatch("pointermove", 160, 100);
    dispatch("pointermove", 160, 160);
    dispatch("pointermove", 125, 160);
    dispatch("pointermove", 130, 130);

    assert.equal(areaState.get(), null);
    assert.equal(capturedPointers.has(1), true);
});

test("moving directly back to the start completes the area", () => {
    const {areaState, capturedPointers, dispatch} = drawingHarness();

    dispatch("pointerdown", 100, 100);
    dispatch("pointermove", 160, 100);
    dispatch("pointermove", 160, 160);
    dispatch("pointermove", 100, 100);

    assert.equal(areaState.get()?.type, "Polygon");
    assert.equal(capturedPointers.has(1), false);
});

function wheelEvent(options = {}) {
    return {
        deltaY: 40,
        deltaX: 0,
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
    const scrolls = [];
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {
            defaultView: {
                innerHeight: 800,
                scrollBy: options => scrolls.push(options),
            },
        },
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
    assert.equal(pageWheel.defaultPrevented, true);
    assert.deepEqual(scrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.equal(zooms.length, 0);

    time += 500;
    const globeWheel = wheelEvent();
    handleWheel(globeWheel);
    assert.equal(globeWheel.defaultPrevented, true);
    assert.equal(globeWheel.propagationStopped, true);
    assert.deepEqual(zooms, [[3.84, {duration: 0}]]);

    const browserZoomWheel = wheelEvent({ctrlKey: true});
    handleWheel(browserZoomWheel);
    assert.equal(browserZoomWheel.defaultPrevented, false);
    assert.equal(zooms.length, 1);
});

test("wheel input after drawing scrolls the page at reduced speed instead of zooming", () => {
    const scrolls = [];
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {
            defaultView: {
                innerHeight: 800,
                scrollBy: options => scrolls.push(options),
            },
        },
    };
    const zooms = [];
    let time = 1000;
    const zoomCooldown = new WheelZoomCooldown({clock: () => time});
    zoomCooldown.recordDrawingComplete();
    const action = createGlobeWheelAction({
        canvas,
        map: {
            unproject: point => ({lng: point[0], lat: point[1]}),
            project: () => ({x: 20, y: 30}),
            getZoom: () => 4,
            zoomTo: (...args) => zooms.push(args),
        },
        zoomCooldown,
    });

    time += 1;
    const event = wheelEvent();
    action(event);

    assert.equal(event.defaultPrevented, true);
    assert.deepEqual(scrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.equal(zooms.length, 0);
});

test("wheel input keeps scrolling while a completed area remains selected", () => {
    const scrolls = [];
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {
            defaultView: {
                innerHeight: 800,
                scrollBy: options => scrolls.push(options),
            },
        },
    };
    const zooms = [];
    let time = 1000;
    let areaSelected = false;
    const zoomCooldown = new WheelZoomCooldown({clock: () => time});
    const action = createGlobeWheelAction({
        canvas,
        map: {
            unproject: point => ({lng: point[0], lat: point[1]}),
            project: () => ({x: 20, y: 30}),
            getZoom: () => 4,
            zoomTo: (...args) => zooms.push(args),
        },
        zoomCooldown,
        canZoom: () => !areaSelected,
    });

    areaSelected = true;
    zoomCooldown.recordDrawingComplete();
    time += 5_000;
    const event = wheelEvent();
    action(event);

    assert.equal(event.defaultPrevented, true);
    assert.deepEqual(scrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.equal(zooms.length, 0);
});

test("wheel input over a selected area scrolls the nearest dialog instead of the page", () => {
    const dialogScrolls = [];
    const pageScrolls = [];
    const dialog = {
        clientHeight: 300,
        scrollHeight: 700,
        scrollBy: options => dialogScrolls.push(options),
        parentElement: null,
    };
    const globeWrapper = {parentElement: dialog};
    const canvas = {
        clientHeight: 200,
        parentElement: globeWrapper,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {
            defaultView: {
                innerHeight: 800,
                getComputedStyle: element => ({overflowY: element === dialog ? "auto" : "visible"}),
                scrollBy: options => pageScrolls.push(options),
            },
        },
    };
    const action = createGlobeWheelAction({
        canvas,
        map: {},
        zoomCooldown: new WheelZoomCooldown(),
        canZoom: () => false,
    });

    const event = wheelEvent();
    action(event);

    assert.equal(event.defaultPrevented, true);
    assert.deepEqual(dialogScrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.deepEqual(pageScrolls, []);
});

test("shift-wheel keeps its horizontal page-scroll direction", () => {
    const scrolls = [];
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {
            defaultView: {
                innerHeight: 800,
                scrollBy: options => scrolls.push(options),
            },
        },
    };
    const action = createGlobeWheelAction({
        canvas,
        map: {},
        zoomCooldown: new WheelZoomCooldown(),
    });
    const event = wheelEvent({shiftKey: true});

    action(event);

    assert.equal(event.defaultPrevented, true);
    assert.deepEqual(scrolls, [{left: 20, top: 0, behavior: "auto"}]);
});

test("the globe wheel action ignores points outside the globe surface", () => {
    const scrolls = [];
    const canvas = {
        clientHeight: 200,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {
            defaultView: {
                innerHeight: 800,
                scrollBy: options => scrolls.push(options),
            },
        },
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

    assert.equal(event.defaultPrevented, true);
    assert.deepEqual(scrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.equal(zooms.length, 0);
});