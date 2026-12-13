import assert from 'node:assert/strict';
import test from 'node:test';
import {
    buildAdjacencyGraph,
    buildColoringGraph,
    canBeVisibleTogether,
    colorGraph,
    createGrayscalePalette,
    findColorConflicts,
} from './generate-region-colors.mjs';

function createRegions() {
    const points = [
        [0, 0], [1, 0], [1, 1], [0, 1],
        [1.000005, 0], [2, 0], [2, 1], [0.999995, 1],
        [1, 1], [2, 1], [2, 2], [1, 2],
        [0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8],
        [1, 0.5], [1, 1], [1, 0], [2, 0], [2, 1],
        [1, 0.2], [2, 0.2], [2, 0.8], [1, 0.8],
    ];
    const regions = new Map([
        ['parent', {id: 'parent', parent: null, minZoom: 0, rings: [[0, 1, 2, 3]]}],
        ['child', {id: 'child', parent: 'parent', minZoom: 4, rings: [[4, 5, 6, 7]]}],
        ['point-touch', {id: 'point-touch', parent: 'parent', minZoom: 4, rings: [[8, 9, 10, 11]]}],
        ['contained', {id: 'contained', parent: 'parent', minZoom: 4, rings: [[12, 13, 14, 15]]}],
        ['split-edge', {id: 'split-edge', parent: 'parent', minZoom: 4, rings: [[18, 19, 20, 17, 16]]}],
        ['partial-edge', {id: 'partial-edge', parent: 'parent', minZoom: 4, rings: [[21, 22, 23, 24]]}],
    ]);
    return {points, regions};
}

test('grannskap kräver gemensam gränslängd och tål koordinatfel och olika segmentering', () => {
    const {points, regions} = createRegions();
    const graph = buildAdjacencyGraph(points, regions);

    assert.equal(graph.get('parent').has('child'), true);
    assert.equal(graph.get('parent').has('split-edge'), true);
    assert.equal(graph.get('parent').has('partial-edge'), true);
    assert.equal(graph.get('parent').has('point-touch'), false);
    assert.equal(graph.get('parent').has('contained'), false);
});

test('föräldrar, barn och syskon grannskap filtreras enligt gemensam synlighet', () => {
    const regions = new Map([
        ['root', {parent: null, minZoom: 0}],
        ['hidden', {parent: 'root', minZoom: Infinity}],
        ['visible', {parent: 'root', minZoom: 2}],
        ['nested', {parent: 'visible', minZoom: 5}],
        ['always', {parent: null, minZoom: -Infinity}],
    ]);

    assert.equal(canBeVisibleTogether('root', 'visible', regions), true);
    assert.equal(canBeVisibleTogether('visible', 'nested', regions), true);
    assert.equal(canBeVisibleTogether('hidden', 'visible', regions), false);
    assert.equal(canBeVisibleTogether('always', 'visible', regions), true);

    const fixture = createRegions();
    fixture.regions.get('child').minZoom = Infinity;
    assert.equal(buildAdjacencyGraph(fixture.points, fixture.regions).get('parent').has('child'), false);
});

test('föräldrar och barn får alltid olika färg även utan delad gräns eller samtidig synlighet', () => {
    const fixture = createRegions();
    fixture.regions.get('child').minZoom = Infinity;
    const geographicGraph = buildAdjacencyGraph(fixture.points, fixture.regions);
    const coloringGraph = buildColoringGraph(fixture.points, fixture.regions);

    assert.equal(geographicGraph.get('parent').has('contained'), false);
    assert.equal(canBeVisibleTogether('parent', 'child', fixture.regions), false);
    assert.equal(coloringGraph.get('parent').has('contained'), true);
    assert.equal(coloringGraph.get('parent').has('child'), true);

    const colors = colorGraph(coloringGraph, new Map([['parent', 0]]), {rootId: 'parent'});
    assert.equal(colors.get('parent'), 0);
    assert.notEqual(colors.get('child'), colors.get('parent'));
    assert.notEqual(colors.get('contained'), colors.get('parent'));
    assert.deepEqual(findColorConflicts(coloringGraph, colors), []);
});

test('DSATUR färgar alla noder deterministiskt, återanvänder färger och respekterar grannar', () => {
    const graph = new Map([
        ['a', new Set(['b', 'c'])],
        ['b', new Set(['a', 'c'])],
        ['c', new Set(['a', 'b'])],
        ['isolated', new Set()],
    ]);
    const first = colorGraph(graph);
    const second = colorGraph(graph);

    assert.deepEqual([...first], [...second]);
    assert.equal(first.size, graph.size);
    assert.deepEqual(findColorConflicts(graph, first), []);
    assert.equal(new Set(first.values()).size, 3);
    assert.equal(first.get('isolated'), first.get('a'));
});

test('tidigare färger behålls när de fortfarande är giltiga', () => {
    const graph = new Map([
        ['left', new Set(['right'])],
        ['right', new Set(['left'])],
        ['far', new Set()],
    ]);
    const previous = new Map([['left', 2], ['right', 5], ['far', 2]]);
    const colors = colorGraph(graph, previous);

    assert.deepEqual([...colors], [['left', 2], ['right', 5], ['far', 2]]);
    assert.deepEqual(findColorConflicts(graph, colors), []);
});

test('rotregionen ensam använder den ljusaste färgen', () => {
    const graph = new Map([
        ['root', new Set(['child', 'sibling'])],
        ['child', new Set(['root'])],
        ['sibling', new Set(['root'])],
    ]);
    const previous = new Map([['root', 0], ['child', 0], ['sibling', 0]]);
    const colors = colorGraph(graph, previous, {rootId: 'root'});

    assert.equal(colors.get('root'), 0);
    assert.ok([...colors].every(([id, color]) => id === 'root' || color !== 0));
    assert.deepEqual(findColorConflicts(graph, colors), []);
    assert.equal(colors.get('child'), colors.get('sibling'));
});

test('gråskale-paletten innehåller unika nyanser utan färgkanaler', () => {
    const palette = createGrayscalePalette(5);

    assert.equal(palette.length, 5);
    assert.equal(new Set(palette).size, 5);
    assert.ok(palette.every((color) => /^#([0-9a-f]{2})\1{2}$/i.test(color)));
    assert.ok(palette.every((color) => Number.parseInt(color.slice(1, 3), 16) >= 210));
    assert.throws(() => createGrayscalePalette(37), /Gråskalan stöder/);
});