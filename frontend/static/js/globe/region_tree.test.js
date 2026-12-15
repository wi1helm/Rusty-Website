import assert from "node:assert/strict";
import test from "node:test";
import { RegionTree } from "./region_tree.js";

function createTree() {
    return new RegionTree({
        points: [
            [0, 0],
            [4, 0],
            [4, 3],
            [0, 3],
            [1, 1],
            [3, 1],
            [2, 2],
            [6, 0],
            [6, 1]
        ],
        regions: {
            jorden: { name: "Jorden", parent: null, rings: [[0, 1, 2, 3]] }
        }
    });
}

test("addRegion stores region metadata and notifies listeners", () => {
    const tree = createTree();
    let changes = 0;
    tree.onChange(() => changes++);

    tree.addRegion({
        id: "land",
        name: "Land",
        parent: "jorden",
        rings: [[4, 5, 6]],
        minZoom: 2
    });

    assert.deepEqual(tree.children("jorden").map(({id}) => id), ["land"]);
    assert.equal(tree.get("land").minZoom, 2);
    assert.equal(changes, 1);

    tree.setMinZoom("land", 3);

    assert.equal(tree.get("land").minZoom, 3);
    assert.equal(changes, 2);
});

test("addRegion rejects invalid region relationships and rings", () => {
    const tree = createTree();

    assert.throws(() => tree.addRegion({id: "jorden", parent: "jorden", rings: []}), Error);
    assert.throws(() => tree.addRegion({id: "unknown-parent", parent: "missing", rings: []}), Error);
    assert.throws(() => tree.addRegion({id: "second-root", parent: null, rings: []}), Error);
    assert.throws(() => tree.addRegion({id: "short-ring", parent: "jorden", rings: [[0, 1]]}), Error);
    assert.throws(() => tree.addRegion({id: "unknown-point", parent: "jorden", rings: [[0, 1, 99]]}), Error);
    assert.throws(() => tree.addRegion({
        id: "reused-point",
        parent: "jorden",
        rings: [[0, 1, 2], [0, 3, 4]]
    }), Error);
});

test("visibleRegions respects zoom thresholds and returns parents before children", () => {
    const tree = createTree();
    tree.addRegion({id: "land", parent: "jorden", rings: [[4, 5, 6]], minZoom: 2});
    tree.addRegion({id: "city", parent: "land", rings: [], minZoom: 4});
    tree.addRegion({id: "island", parent: "jorden", rings: [[1, 7, 8]], minZoom: 1});

    assert.deepEqual(tree.visibleRegions(0).map(({id}) => id), ["jorden"]);
    assert.deepEqual(tree.visibleRegions(1).map(({id}) => id), ["jorden", "island"]);
    assert.deepEqual(tree.visibleRegions(2).map(({id}) => id), ["jorden", "land", "island"]);
    assert.deepEqual(tree.visibleRegions(4).map(({id}) => id), ["jorden", "land", "city", "island"]);
});

test("visibleRegions always includes the root regardless of its minZoom", () => {
    const tree = createTree();
    tree.setMinZoom("jorden", 100);

    assert.deepEqual(tree.visibleRegions(1.5).map(({id}) => id), ["jorden"]);
});

test("bounds returns the outer coordinates of a region", () => {
    const tree = createTree();

    assert.deepEqual(tree.bounds("jorden"), [[0, 0], [4, 3]]);
    tree.addRegion({id: "empty", parent: "jorden", rings: []});
    assert.equal(tree.bounds("empty"), null);
    assert.equal(tree.bounds("missing"), null);
});

test("addRegionFromGeometry creates fresh points from outer rings", () => {
    const tree = createTree();
    const initialPointCount = tree.points.length;

    tree.addRegionFromGeometry({id: "mapped", parent: "jorden", minZoom: 3}, {
        type: "Polygon",
        coordinates: [
            [[10, 10], [11, 10], [11, 11], [10, 10]],
            [[10.2, 10.2], [10.4, 10.2], [10.3, 10.4], [10.2, 10.2]]
        ]
    });

    const region = tree.get("mapped");
    assert.deepEqual(region.rings, [[initialPointCount, initialPointCount + 1, initialPointCount + 2]]);
    assert.deepEqual(tree.bounds("mapped"), [[10, 10], [11, 11]]);
    assert.equal(region.minZoom, 3);
});