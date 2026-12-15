import assert from "node:assert/strict";
import test from "node:test";
import * as geo from "d3-geo";
import {boundsForPlace, createCanvasGlobe, focusPlace} from "./canvas_globe.js";
import {createAreaState} from "./drawing_geometry.js";
import {RegionTree} from "./region_tree.js";

test("Sweden focus bounds are derived from the existing Swedish landscape coordinates", () => {
    const tree = new RegionTree({
        points: [[10, 55], [12, 55], [12, 57], [10, 57], [18, 68], [20, 68], [20, 70], [18, 70]],
        regions: {
            jorden: {parent: null, rings: []},
            south: {parent: "jorden", rings: [[0, 1, 2, 3]], minZoom: 4},
            north: {parent: "jorden", rings: [[4, 5, 6, 7]], minZoom: 4},
        },
    });
    let fittedCamera = null;
    const map = {
        cameraForBounds: bounds => ({bounds}),
        jumpTo: camera => { fittedCamera = camera; },
    };

    assert.deepEqual(boundsForPlace(tree, "sverige"), [[10, 55], [20, 70]]);
    assert.equal(focusPlace(map, tree, "sverige", {duration: 0}), true);
    assert.deepEqual(fittedCamera.bounds, [[10, 55], [20, 70]]);
    assert.equal(focusPlace(map, tree, "unknown", {duration: 0}), false);
});

function createBrowserHarness() {
    const callbacks = new Map();
    const previousRequestAnimationFrame = globalThis.requestAnimationFrame;
    const previousCancelAnimationFrame = globalThis.cancelAnimationFrame;
    let nextFrame = 1;
    globalThis.requestAnimationFrame = (callback) => {
        const id = nextFrame++;
        callbacks.set(id, callback);
        return id;
    };
    globalThis.cancelAnimationFrame = (id) => callbacks.delete(id);

    const handlers = new Map();
    const context = {
        beginPath() {}, clearRect() {}, moveTo() {}, lineTo() {}, arc() {}, closePath() {},
        bezierCurveTo() {}, fill() {}, stroke() {}, setTransform() {},
    };
    const canvas = {
        width: 0,
        height: 0,
        clientWidth: 400,
        clientHeight: 400,
        style: {},
        dataset: {},
        classList: {toggle() {}},
        setAttribute() {},
        getContext: () => context,
        addEventListener: (type, handler) => handlers.set(type, handler),
        removeEventListener: (type) => handlers.delete(type),
        getBoundingClientRect: () => ({left: 0, top: 0, width: 400, height: 400}),
        setPointerCapture() {},
        hasPointerCapture: () => false,
        remove() {},
    };
    context.canvas = canvas;
    const document = {createElement: () => canvas};
    const container = {
        ownerDocument: document,
        clientWidth: 400,
        clientHeight: 400,
        append() {},
        getBoundingClientRect: () => ({width: 400, height: 400}),
    };
    const flushFrames = () => {
        for (const [id, callback] of [...callbacks]) {
            callbacks.delete(id);
            callback(1000);
        }
    };

    return {
        canvas,
        container,
        handlers,
        flushFrames,
        restore() {
            globalThis.requestAnimationFrame = previousRequestAnimationFrame;
            globalThis.cancelAnimationFrame = previousCancelAnimationFrame;
        },
    };
}

test("canvas drag and zoom change the view without changing saved geographic coordinates", () => {
    const browser = createBrowserHarness();
    const polygon = {
        type: "Polygon",
        coordinates: [[[0, 0], [1, 0], [1, 1], [0, 0]]],
    };
    const areaState = createAreaState(polygon);
    const tree = new RegionTree({
        points: [[-5, -5], [5, -5], [5, 5], [-5, 5], [-1, -1], [1, -1], [1, 1], [-1, 1]],
        regions: {
            jorden: {parent: null, rings: [[0, 1, 2, 3]]},
            landscape: {parent: "jorden", rings: [[4, 5, 6, 7]], minZoom: 4},
        },
    });
    let globe;

    try {
        globe = createCanvasGlobe({
            container: browser.container,
            tree,
            geo,
            areaState,
            regionColors: new Map([["jorden", 0], ["landscape", 1]]),
            regionPalette: ["#dddddd", "#bbbbbb"],
            view: {center: [0, 0], zoom: 4},
            drawing: true,
        });
        browser.flushFrames();
        const selectedAreaBeforeNavigation = areaState.get();
        const source = [0.5, 0.5];
        const point = globe.map.project(source);
        assert.ok(point);
        assert.ok(Math.abs(globe.map.unproject([point.x, point.y]).lng - source[0]) < 1e-9);

        browser.handlers.get("pointerdown")({pointerId: 1, pointerType: "mouse", button: 0, clientX: 200, clientY: 200, preventDefault() {}});
        browser.handlers.get("pointerup")({pointerId: 1, clientX: 200, clientY: 200});
        assert.equal(areaState.get().type, "MultiPolygon");
        const selectedArea = areaState.get();
        assert.notDeepEqual(selectedArea, selectedAreaBeforeNavigation);

        browser.handlers.get("pointerdown")({pointerId: 2, pointerType: "mouse", button: 0, clientX: 200, clientY: 200, preventDefault() {}});
        browser.handlers.get("pointermove")({pointerId: 2, pointerType: "mouse", clientX: 220, clientY: 205, preventDefault() {}});
        browser.handlers.get("pointerup")({pointerId: 2, clientX: 220, clientY: 205});
        globe.map.zoomTo(5, {duration: 0});
        browser.flushFrames();

        assert.deepEqual(areaState.get(), selectedArea);
        const movedPoint = globe.map.project(source);
        assert.ok(movedPoint);
        const restored = globe.map.unproject([movedPoint.x, movedPoint.y]);
        assert.ok(Math.abs(restored.lng - source[0]) < 1e-9);
        assert.ok(Math.abs(restored.lat - source[1]) < 1e-9);
    } finally {
        globe?.map.remove();
        browser.restore();
    }
});

test("pinch zoom does not turn the remaining touch into a landscape click", () => {
    const browser = createBrowserHarness();
    const tree = new RegionTree({
        points: [[-5, -5], [5, -5], [5, 5], [-5, 5], [-1, -1], [1, -1], [1, 1], [-1, 1]],
        regions: {
            jorden: {parent: null, rings: [[0, 1, 2, 3]]},
            landscape: {parent: "jorden", rings: [[4, 5, 6, 7]], minZoom: 4},
        },
    });
    const areaState = createAreaState();
    let globe;

    try {
        globe = createCanvasGlobe({
            container: browser.container,
            tree,
            geo,
            areaState,
            regionColors: new Map([["jorden", 0], ["landscape", 1]]),
            regionPalette: ["#dddddd", "#bbbbbb"],
            drawing: true,
            view: {center: [0, 0], zoom: 4},
        });
        browser.flushFrames();
        browser.handlers.get("pointerdown")({pointerId: 1, pointerType: "touch", clientX: 180, clientY: 200, preventDefault() {}});
        browser.handlers.get("pointerdown")({pointerId: 2, pointerType: "touch", clientX: 220, clientY: 200, preventDefault() {}});
        browser.handlers.get("pointermove")({pointerId: 2, pointerType: "touch", clientX: 260, clientY: 200, preventDefault() {}});
        browser.handlers.get("pointerup")({pointerId: 2, pointerType: "touch", clientX: 260, clientY: 200});
        browser.handlers.get("pointerup")({pointerId: 1, pointerType: "touch", clientX: 180, clientY: 200});

        assert.ok(globe.map.getZoom() > 4);
        assert.equal(areaState.get(), null);
    } finally {
        globe?.map.remove();
        browser.restore();
    }
});