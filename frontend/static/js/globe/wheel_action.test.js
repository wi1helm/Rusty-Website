import assert from "node:assert/strict";
import test from "node:test";
import {createGlobeWheelAction} from "./wheel_action.js";
import {WheelZoomCooldown} from "./wheel_zoom.js";

function wheelEvent(options = {}) {
    return {
        deltaX: 0,
        deltaY: 40,
        deltaMode: 0,
        shiftKey: false,
        ctrlKey: false,
        metaKey: false,
        defaultPrevented: false,
        propagationStopped: false,
        preventDefault() { this.defaultPrevented = true; },
        stopPropagation() { this.propagationStopped = true; },
        ...options,
    };
}

function wheelHarness({mapOverrides = {}, scrollTarget = {}, canvasOverrides = {}, zoomCooldown} = {}) {
    const scrolls = [];
    const view = {
        innerHeight: 800,
        scrollBy: options => scrolls.push(options),
        ...scrollTarget,
    };
    const canvas = {
        clientHeight: 200,
        parentElement: null,
        getBoundingClientRect: () => ({left: 10, top: 20}),
        ownerDocument: {defaultView: view},
        ...canvasOverrides,
    };
    const zooms = [];
    const map = {
        unproject: point => ({lng: point[0], lat: point[1]}),
        project: point => ({x: point[0], y: point[1]}),
        getZoom: () => 4,
        zoomTo: (...args) => zooms.push(args),
        ...mapOverrides,
    };
    const action = createGlobeWheelAction({canvas, map, zoomCooldown: zoomCooldown ?? new WheelZoomCooldown()});
    return {action, scrolls, zooms};
}

test("wheel zooms only over the visible globe and preserves browser zoom shortcuts", () => {
    const {action, scrolls, zooms} = wheelHarness();
    const globeWheel = wheelEvent({clientX: 30, clientY: 50});

    action(globeWheel);

    assert.equal(globeWheel.defaultPrevented, true);
    assert.equal(globeWheel.propagationStopped, true);
    assert.deepEqual(zooms, [[3.84, {duration: 160}]]);
    const browserZoom = wheelEvent({ctrlKey: true});
    action(browserZoom);
    assert.equal(browserZoom.defaultPrevented, false);
    assert.deepEqual(scrolls, []);
});

test("wheel cooldown scrolls the page after scrolling or completing a drawing", () => {
    let time = 1_000;
    const cooldown = new WheelZoomCooldown({clock: () => time});
    const {action, scrolls, zooms} = wheelHarness({zoomCooldown: cooldown});
    cooldown.recordPageScroll();
    const pageWheel = wheelEvent({clientX: 30, clientY: 50});
    action(pageWheel);
    assert.deepEqual(scrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.equal(zooms.length, 0);

    time += 500;
    const globeWheel = wheelEvent({clientX: 30, clientY: 50});
    action(globeWheel);
    assert.equal(globeWheel.defaultPrevented, true);
    assert.equal(zooms.length, 1);

    cooldown.recordDrawingComplete();
    time += 1;
    action(wheelEvent({clientX: 30, clientY: 50}));
    assert.equal(zooms.length, 1);
});

test("wheel input scrolls the nearest dialog, keeps shift-wheel horizontal, and avoids off-globe zoom", () => {
    const dialogScrolls = [];
    const pageScrolls = [];
    const dialog = {
        clientHeight: 300,
        scrollHeight: 700,
        scrollBy: options => dialogScrolls.push(options),
        parentElement: null,
    };
    const wrapper = {parentElement: dialog};
    const {action, scrolls, zooms} = wheelHarness({
        scrollTarget: {
            getComputedStyle: element => ({overflowY: element === dialog ? "auto" : "visible"}),
            scrollBy: options => pageScrolls.push(options),
        },
        canvasOverrides: {parentElement: wrapper},
    });
    const dialogWheel = wheelEvent();
    action(dialogWheel);
    assert.equal(dialogWheel.defaultPrevented, true);
    assert.deepEqual(dialogScrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.deepEqual(pageScrolls, []);

    const shiftWheel = wheelEvent({shiftKey: true});
    action(shiftWheel);
    assert.deepEqual(pageScrolls, [{left: 20, top: 0, behavior: "auto"}]);

    const {action: offGlobeAction, scrolls: offGlobeScrolls, zooms: offGlobeZooms} = wheelHarness({
        mapOverrides: {project: () => ({x: 70, y: 50})},
    });
    const offGlobeWheel = wheelEvent({clientX: 30, clientY: 50});
    offGlobeAction(offGlobeWheel);
    assert.equal(offGlobeWheel.defaultPrevented, true);
    assert.deepEqual(offGlobeScrolls, [{left: 0, top: 20, behavior: "auto"}]);
    assert.deepEqual(offGlobeZooms, []);
    assert.deepEqual(scrolls, []);
    assert.deepEqual(zooms, []);
});