import assert from 'node:assert/strict';
import test from 'node:test';
import {GlobeInteractionIntent} from './interaction-intent.js';

test('unmodified wheel defaults to page scroll and modifier wheel zooms the globe', () => {
    const intent = new GlobeInteractionIntent();

    assert.equal(intent.predictWheel({deltaY: 40}), 'page');
    assert.equal(intent.predictWheel({deltaY: 40, ctrlKey: true}), 'map');
    assert.equal(intent.predictWheel({deltaY: 40, metaKey: true}), 'map');
});

test('recent globe dragging changes wheel prediction to globe zoom', () => {
    const intent = new GlobeInteractionIntent();

    intent.recordGlobeDrag(100);

    assert.equal(intent.predictWheel({deltaY: 40}, {time: 200}), 'map');
});

test('wheel prediction uses drawing mode, pointer activity, and configurable weights', () => {
    const drawingIntent = new GlobeInteractionIntent({
        threshold: 0.5,
        weights: {drawingMode: 0.6, pointerInside: 0, wheelMap: 0},
    });
    const pointerIntent = new GlobeInteractionIntent({
        threshold: 0.1,
        weights: {pointerMovement: 0.2, pointerInside: 0, wheelMap: 0},
    });

    assert.equal(drawingIntent.predictWheel({deltaY: 40}, {time: 100, mode: 'draw'}), 'map');
    pointerIntent.recordPointerMovement({clientX: 10, clientY: 20}, 300);
    assert.equal(pointerIntent.predictWheel({deltaY: 40}, {time: 400}), 'map');
});

test('page scrolling reinforces page intent only after a page-directed wheel', () => {
    const intent = new GlobeInteractionIntent();

    assert.equal(intent.recordPageScroll(100), false);
    assert.equal(intent.predictWheel({deltaY: 40}, {time: 100}), 'page');
    assert.equal(intent.recordPageScroll(120), true);
    assert.equal(intent.getState(130).lastPageScroll, 120);
    assert.equal(intent.predictWheel({deltaY: 40}, {time: 140}), 'page');
});

test('a recent globe action can outweigh previously observed page scrolling', () => {
    const intent = new GlobeInteractionIntent();

    assert.equal(intent.predictWheel({deltaY: 40}, {time: 100}), 'page');
    intent.recordPageScroll(120);
    intent.recordGlobeDrag(200);

    assert.equal(intent.predictWheel({deltaY: 40}, {time: 210}), 'map');
});

test('interaction scores decay and state is independent for each globe', () => {
    const first = new GlobeInteractionIntent({decayMs: 100});
    const second = new GlobeInteractionIntent({decayMs: 100});

    first.recordMapZoom(100);
    assert.equal(first.predictWheel({deltaY: 20}, {time: 110}), 'map');
    assert.equal(second.predictWheel({deltaY: 20}, {time: 110}), 'page');
    const recentScore = first.getState(120).mapScore;
    assert.ok(first.getState(1000).mapScore < recentScore);
});

test('repeated wheel input cannot grow intent scores beyond the configured cap', () => {
    const intent = new GlobeInteractionIntent({scoreCap: 1});

    for (let time = 0; time < 1000; time += 10) {
        intent.predictWheel({deltaY: 10}, {time});
    }

    assert.ok(intent.getState(1000).pageScore <= 1);
});

test('disabled adaptive intent preserves explicit modifier zoom and normal page scrolling', () => {
    const intent = new GlobeInteractionIntent(false);

    intent.recordGlobeDrag(100);

    assert.equal(intent.predictWheel({deltaY: 40}, {time: 110}), 'page');
    assert.equal(intent.predictWheel({deltaY: 40, ctrlKey: true}, {time: 120}), 'map');
});