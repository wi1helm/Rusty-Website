import assert from "node:assert/strict";
import test from "node:test";
import * as geo from "d3-geo";
import {createCanvasRenderer} from "./canvas_renderer.js";
import {RegionTree} from "./region_tree.js";
import {createGlobeProjection} from "./projection.js";

function createContext() {
    return {
        canvas: {clientWidth: 400, clientHeight: 400},
        fillStyles: [],
        fillCalls: [],
        pathCommands: 0,
        beginPath() {},
        clearRect() {},
        moveTo() { this.pathCommands++; },
        lineTo() { this.pathCommands++; },
        arc() {},
        closePath() {},
        bezierCurveTo() {},
        fill(rule) {
            this.fillStyles.push(this.fillStyle);
            this.fillCalls.push({style: this.fillStyle, rule});
        },
        stroke() {},
    };
}

function createTree() {
    return new RegionTree({
        points: [
            [-8, -8], [8, -8], [8, 8], [-8, 8],
            [-1, -1], [1, -1], [1, 1], [-1, 1],
        ],
        regions: {
            jorden: {parent: null, rings: [[0, 1, 2, 3]]},
            landscape: {parent: "jorden", rings: [[4, 5, 6, 7]], minZoom: 4},
        },
    });
}

test("Canvas renderer respects region zoom thresholds and draws only visible LODs", () => {
    const tree = createTree();
    const renderer = createCanvasRenderer({
        geo,
        tree,
        regionColors: new Map([["jorden", 0], ["landscape", 1]]),
        regionPalette: ["#dddddd", "#bbbbbb"],
    });
    const context = createContext();
    const overview = createGlobeProjection(geo, {center: [0, 0], zoom: 1.5, width: 400, height: 400});

    renderer.draw({context, projection: overview, center: [0, 0], zoom: 1.5, width: 400, height: 400});
    assert.ok(context.fillStyles.includes("#dddddd"));
    assert.ok(!context.fillStyles.includes("#bbbbbb"));

    context.fillStyles.length = 0;
    const regional = createGlobeProjection(geo, {center: [0, 0], zoom: 4, width: 400, height: 400});
    renderer.draw({context, projection: regional, center: [0, 0], zoom: 4, width: 400, height: 400});
    assert.ok(context.fillStyles.includes("#bbbbbb"));
    assert.equal(renderer.pickRegion([0, 0], 4), "landscape");
    assert.equal(renderer.pickRegion([4, 4], 4), null);
    renderer.destroy();
});

test("Canvas region fills keep their land colors while the view crosses the equator", () => {
    const tree = createTree();
    const renderer = createCanvasRenderer({
        geo,
        tree,
        regionColors: new Map([["jorden", 0], ["landscape", 1]]),
        regionPalette: ["#dddddd", "#bbbbbb"],
    });
    const context = createContext();

    try {
        for (const latitude of [8, 0, -8]) {
            context.fillCalls.length = 0;
            const projection = createGlobeProjection(geo, {
                center: [0, latitude], zoom: 4, width: 400, height: 400,
            });
            renderer.draw({context, projection, center: [0, latitude], zoom: 4, width: 400, height: 400});

            const regionFills = context.fillCalls.filter(({style}) => style === "#dddddd" || style === "#bbbbbb");
            assert.deepEqual(regionFills.map(({style}) => style).sort(), ["#bbbbbb", "#dddddd"]);
            assert.ok(regionFills.every(({rule}) => rule === undefined), "region fills should use the normalized nonzero winding rule");
        }
    } finally {
        renderer.destroy();
    }
});

test("Canvas renderer uses overview geometry while interacting and loads detailed world geometry when idle", async () => {
    const tree = new RegionTree({
        points: [[-8, -8], [8, -8], [0, 8]],
        regions: {jorden: {parent: null, rings: [[0, 1, 2]]}},
    });
    const detailedPoints = Array.from({length: 360}, (_, index) => {
        const angle = index * Math.PI / 180;
        return [0.5 * Math.cos(angle), 0.5 * Math.sin(angle)];
    });
    let detailRequests = 0;
    let detailReady = 0;
    let detailError = null;
    const renderer = createCanvasRenderer({
        geo,
        tree,
        regionColors: new Map([["jorden", 0]]),
        regionPalette: ["#dddddd"],
        loadWorldDetail: async () => {
            detailRequests++;
            return {
                points: detailedPoints,
                regions: {jorden: {name: "Jorden", parent: null, rings: [detailedPoints.map((_, index) => index)]}},
            };
        },
        onWorldDetailReady: () => { detailReady++; },
        onWorldDetailError: error => { detailError = error; },
    });
    const context = createContext();
    const draw = (zoom, interactionActive) => {
        const projection = createGlobeProjection(geo, {center: [0, 0], zoom, width: 400, height: 400});
        context.pathCommands = 0;
        renderer.draw({
            context,
            projection,
            center: [0, 0],
            zoom,
            width: 400,
            height: 400,
            interactionActive,
        });
        return context.pathCommands;
    };

    try {
        draw(4, false);
        assert.equal(detailRequests, 0);
        const overviewCommands = draw(7, true);
        assert.equal(detailRequests, 0);
        draw(7, false);
        await new Promise(resolve => setImmediate(resolve));
        assert.equal(detailRequests, 1);
        assert.equal(detailReady, 1);
        assert.equal(detailError, null);
        const detailedCommands = draw(7, false);
        assert.ok(detailedCommands > overviewCommands);
    } finally {
        renderer.destroy();
    }
});

test("landscape render LOD never changes exact region picking or saved geometry", () => {
    const rootPoints = [[-30, -30], [30, -30], [30, 30], [-30, 30]];
    const exactLandscapePoints = Array.from({length: 24}, (_, index) => {
        const angle = index * Math.PI / 12;
        return [2 * Math.cos(angle), 2 * Math.sin(angle)];
    });
    const exactPoints = [...rootPoints, ...exactLandscapePoints];
    const exactRing = exactLandscapePoints.map((_, index) => index + rootPoints.length);
    const tree = new RegionTree({
        points: exactPoints,
        regions: {
            jorden: {parent: null, rings: [[0, 1, 2, 3]]},
            landscape: {parent: "jorden", minZoom: 4, rings: [exactRing]},
        },
    });
    const simplifiedPoints = [[-2, -2], [2, -2], [2, 2], [-2, 2]];
    const renderer = createCanvasRenderer({
        geo,
        tree,
        interactionRegions: {
            points: simplifiedPoints,
            regions: {landscape: {parent: "jorden", minZoom: 4, rings: [[0, 1, 2, 3]]}},
        },
        regionColors: new Map([["jorden", 0], ["landscape", 1]]),
        regionPalette: ["#dddddd", "#bbbbbb"],
    });
    const context = createContext();

    try {
        assert.equal(renderer.pickRegion([0, 0], 4), "landscape");
        const savedGeometry = renderer.geometryForRegion("landscape");
        assert.equal(savedGeometry.type, "MultiPolygon");
        assert.equal(savedGeometry.coordinates[0][0].length, exactRing.length + 1);
        assert.deepEqual(savedGeometry.coordinates[0][0][0], savedGeometry.coordinates[0][0].at(-1));
        assert.deepEqual(savedGeometry.coordinates[0][0][0], exactPoints[exactRing[0]]);

        const regionalProjection = createGlobeProjection(geo, {center: [0, 0], zoom: 4, width: 400, height: 400});
        context.pathCommands = 0;
        renderer.draw({context, projection: regionalProjection, center: [0, 0], zoom: 4, width: 400, height: 400, interactionActive: true});
        const lodPathCommands = context.pathCommands;
        const detailedProjection = createGlobeProjection(geo, {center: [0, 0], zoom: 7, width: 400, height: 400});
        context.pathCommands = 0;
        renderer.draw({context, projection: detailedProjection, center: [0, 0], zoom: 7, width: 400, height: 400, interactionActive: false});
        assert.ok(context.pathCommands > lodPathCommands, `expected detailed path to exceed LOD path (${context.pathCommands} <= ${lodPathCommands})`);
    } finally {
        renderer.destroy();
    }
});