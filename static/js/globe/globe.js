// Ritaren. Ritar ett RegionTree på en MapLibre-glob: föräldrar under, barn ovanpå.
// Känner inte till några särskilda regioner. MapLibre GL JS v6 laddas som ES-modul.
import * as maplibregl from '../vendor/maplibre-gl/maplibre-gl.mjs';
import {createAreaState, polygonToFeature, traceToPolygon, unwrapLongitudes} from './drawing-geometry.js';
import {GlobeInteractionIntent} from './interaction-intent.js';

const MAX_MERCATOR_LATITUDE = 85.0511;

/** Region -> GeoJSON MultiPolygon. Varje ring stängs genom att första punkten läggs sist. */
export function regionToGeometry(points, region) {
    return {
        type: 'MultiPolygon',
        coordinates: region.rings.map((ring) => {
            // GeoJSON-källor tilas i Web Mercator även när kartan använder globprojektion.
            const coords = unwrapLongitudes(ring.map((id) => {
                const [longitude, latitude] = points[id];
                return [longitude, Math.max(-MAX_MERCATOR_LATITUDE, Math.min(MAX_MERCATOR_LATITUDE, latitude))];
            }));
            const doubleArea = coords.reduce((area, point, index) => {
                const next = coords[(index + 1) % coords.length];
                return area + point[0] * next[1] - next[0] * point[1];
            }, 0);
            if (doubleArea < 0) coords.reverse();
            coords.push([...coords[0]]);
            return [coords];
        }),
    };
}

/**
 * Flytta kameran till en plats.
 * place: region-id (t.ex. 'sverige') eller [lon, lat].
 */
export function focusPlace(map, tree, place, {duration = 800} = {}) {
    let camera = null;
    if (Array.isArray(place)) {
        camera = {center: place, zoom: 4};
    } else if (place) {
        const bounds = tree.bounds(place);
        if (bounds) camera = map.cameraForBounds(bounds, {padding: 40, maxZoom: 6});
    }
    if (!camera) return false;
    if (duration === 0) map.jumpTo(camera);
    else map.flyTo({...camera, duration});
    return true;
}

function renderFeature(feature) {
    if (!feature) return null;
    if (feature.geometry.type === 'Polygon') {
        return {
            ...feature,
            geometry: {
                ...feature.geometry,
                coordinates: feature.geometry.coordinates.map((ring) => {
                    const unwrapped = unwrapLongitudes(ring.slice(0, -1));
                    return [...unwrapped, [...unwrapped[0]]];
                }),
            },
        };
    }
    if (feature.geometry.type === 'LineString') {
        return {
            ...feature,
            geometry: {...feature.geometry, coordinates: unwrapLongitudes(feature.geometry.coordinates)},
        };
    }
    return feature;
}

function createInteractionController(map, {
    areaState,
    onAreaChange,
    navigation,
    drawing,
    toolbar,
    initialMode,
    interactionIntent,
}) {
    const canvas = map.getCanvas();
    const scrollTarget = canvas.ownerDocument.defaultView;
    const intent = new GlobeInteractionIntent(interactionIntent);
    const minimumSampleDistance = 4;
    const closureTolerance = 10;
    let activePointerId = null;
    let activePanPointerId = null;
    let lastPanPosition = null;
    let panIntentRecorded = false;
    let startPosition = null;
    let lastSamplePosition = null;
    let coordinates = [];
    let selectedArea = polygonToFeature(areaState.get());
    let traceFeature = null;
    let closeTarget = false;
    let mode = initialMode === 'draw' && drawing ? 'draw' : navigation ? 'navigate' : drawing ? 'draw' : 'disabled';
    const history = [];
    let toolbarElement = null;
    const buttons = {};

    const pushHistory = (area) => {
        history.push(area ? area.geometry : null);
        if (history.length > 20) history.shift();
    };

    const updateDrawing = () => {
        const startPoint = coordinates.length ? {
            type: 'Feature',
            properties: {role: 'start', closeTarget},
            geometry: {type: 'Point', coordinates: coordinates[0]},
        } : null;
        map.getSource('area-drawing')?.setData({
            type: 'FeatureCollection',
            features: [renderFeature(selectedArea), renderFeature(traceFeature), startPoint].filter(Boolean),
        });
        updateToolbar();
    };

    const setTrace = (closed = false) => {
        if (!coordinates.length) return;
        const firstCoordinate = coordinates[0];
        const lastCoordinate = coordinates[coordinates.length - 1];
        const lineCoordinates = closed && (lastCoordinate[0] !== firstCoordinate[0]
            || lastCoordinate[1] !== firstCoordinate[1])
            ? [...coordinates, coordinates[0]]
            : coordinates;
        const polygon = closed ? traceToPolygon(coordinates) : null;
        if (polygon) {
            pushHistory(selectedArea);
            selectedArea = polygon;
            traceFeature = null;
            areaState.set(polygon.geometry);
            onAreaChange?.(areaState.get());
            coordinates = [];
            startPosition = null;
            closeTarget = false;
        } else {
            traceFeature = lineCoordinates.length > 1 ? {
                type: 'Feature',
                properties: {},
                geometry: {type: 'LineString', coordinates: lineCoordinates},
            } : null;
        }
        updateDrawing();
    };
    const endGesture = () => {
        activePointerId = null;
        lastSamplePosition = null;
    };
    const isNearStart = (event) => {
        if (!startPosition) return false;
        const bounds = canvas.getBoundingClientRect();
        const x = event.clientX - bounds.left - startPosition[0];
        const y = event.clientY - bounds.top - startPosition[1];
        return Math.hypot(x, y) <= closureTolerance;
    };
    const updateTrace = (event, force = false) => {
        if (event.pointerId !== activePointerId) return;
        const bounds = canvas.getBoundingClientRect();
        const position = [event.clientX - bounds.left, event.clientY - bounds.top];
        if (lastSamplePosition) {
            const dx = position[0] - lastSamplePosition[0];
            const dy = position[1] - lastSamplePosition[1];
            if (!force && Math.hypot(dx, dy) < minimumSampleDistance) return;
        }

        const location = map.unproject(position);
        if (!Number.isFinite(location.lng) || !Number.isFinite(location.lat)
            || location.lat < -90 || location.lat > 90) return;
        const longitude = ((location.lng + 180) % 360 + 360) % 360 - 180;
        const coordinate = [longitude, location.lat];
        if (coordinates.length) {
            const previous = coordinates.at(-1);
            if (previous[0] === coordinate[0] && previous[1] === coordinate[1]) return;
        }
        coordinates.push(coordinate);
        lastSamplePosition = position;
        setTrace();
    };
    const onPointerDown = (event) => {
        if (mode !== 'draw' || !map.getSource('area-drawing')) return;
        if (event.button === 2 && activePanPointerId === null) {
            event.preventDefault();
            event.stopPropagation();
            activePanPointerId = event.pointerId;
            lastPanPosition = [event.clientX, event.clientY];
            panIntentRecorded = false;
            canvas.setPointerCapture(event.pointerId);
            return;
        }
        if (event.button !== 0 || activePointerId !== null || activePanPointerId !== null) return;
        event.preventDefault();
        event.stopPropagation();
        intent.recordDrawingAction();
        activePointerId = event.pointerId;
        lastSamplePosition = null;
        if (!coordinates.length) {
            startPosition = [event.clientX - canvas.getBoundingClientRect().left,
                event.clientY - canvas.getBoundingClientRect().top];
            traceFeature = null;
        }
        canvas.setPointerCapture(event.pointerId);
        updateTrace(event, true);
    };
    const onPointerMove = (event) => {
        intent.recordPointerMovement(event);
        if (event.pointerId === activePanPointerId) {
            const dx = event.clientX - lastPanPosition[0];
            const dy = event.clientY - lastPanPosition[1];
            lastPanPosition = [event.clientX, event.clientY];
            if ((dx || dy) && !panIntentRecorded) {
                intent.recordGlobeDrag();
                panIntentRecorded = true;
            }
            map.panBy([-dx, -dy], {duration: 0});
            return;
        }
        if (event.pointerId !== activePointerId) return;
        closeTarget = coordinates.length >= 3 && isNearStart(event);
        updateTrace(event);
        if (closeTarget) updateDrawing();
    };
    const onPointerEnd = (event) => {
        if (event.pointerId === activePanPointerId) {
            activePanPointerId = null;
            lastPanPosition = null;
            panIntentRecorded = false;
            return;
        }
        if (event.pointerId !== activePointerId) return;
        const closed = event.type === 'pointerup' && coordinates.length >= 3 && isNearStart(event);
        if (closed) setTrace(true);
        else if (event.type === 'pointerup') updateTrace(event, true);
        else {
            coordinates = [];
            traceFeature = null;
            startPosition = null;
            closeTarget = false;
            updateDrawing();
        }
        endGesture();
    };
    const onDoubleClick = (event) => {
        if (mode !== 'draw') return;
        event.preventDefault();
        event.stopPropagation();
        if (coordinates.length >= 3) setTrace(true);
    };
    const onContextMenu = (event) => {
        if (mode === 'draw') event.preventDefault();
    };
    const onWheel = (event) => {
        if (event.deltaY === 0) return;
        const predictedIntent = intent.predictWheel(event, {pointerInside: true, mode});
        if (predictedIntent !== 'map') return;
        event.preventDefault();
        event.stopPropagation();
        const deltaScale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? canvas.clientHeight : 1;
        const delta = event.deltaY * deltaScale;
        const bounds = canvas.getBoundingClientRect();
        const around = map.unproject([event.clientX - bounds.left, event.clientY - bounds.top]);
        map.zoomTo(map.getZoom() - delta / intent.wheelZoomSensitivity, {duration: 0, around});
        intent.recordMapZoom();
    };
    const onPageScroll = () => intent.recordPageScroll();
    const onMapDragStart = (event) => {
        if (event.originalEvent) intent.recordGlobeDrag();
    };
    const onMapZoomStart = (event) => {
        if (event.originalEvent) intent.recordMapZoom();
    };
    const cancelDrawing = () => {
        const pointerId = activePointerId;
        activePointerId = null;
        if (pointerId !== null && canvas.hasPointerCapture?.(pointerId)) {
            canvas.releasePointerCapture(pointerId);
        }
        coordinates = [];
        traceFeature = null;
        startPosition = null;
        lastSamplePosition = null;
        closeTarget = false;
        updateDrawing();
    };
    const undo = () => {
        if (coordinates.length) {
            coordinates.pop();
            if (coordinates.length < 2) traceFeature = null;
            else setTrace();
            updateDrawing();
            return true;
        }
        if (!history.length) return false;
        const previous = history.pop();
        selectedArea = polygonToFeature(previous);
        if (previous) areaState.set(previous);
        else areaState.clear();
        onAreaChange?.(areaState.get());
        updateDrawing();
        return true;
    };
    const clear = () => {
        cancelDrawing();
        if (!selectedArea) return false;
        pushHistory(selectedArea);
        selectedArea = null;
        areaState.clear();
        onAreaChange?.(null);
        updateDrawing();
        return true;
    };
    const setMode = (nextMode) => {
        if (!['navigate', 'draw'].includes(nextMode) || (nextMode === 'navigate' && !navigation)
            || (nextMode === 'draw' && !drawing)) return false;
        if (mode !== nextMode) cancelDrawing();
        mode = nextMode;
        if (mode === 'navigate') {
            map.dragPan.enable();
            map.doubleClickZoom.enable();
        } else {
            map.dragPan.disable();
            map.doubleClickZoom.disable();
        }
        updateToolbar();
        return true;
    };
    const updateToolbar = () => {
        for (const [name, button] of Object.entries(buttons)) {
            if (name === 'navigate' || name === 'draw') {
                button.setAttribute('aria-pressed', String(mode === name));
                button.classList.toggle('is-active', mode === name);
            }
        }
        if (buttons.undo) buttons.undo.disabled = !coordinates.length && !history.length;
        if (buttons.clear) buttons.clear.disabled = !selectedArea && !coordinates.length;
        if (buttons.cancel) buttons.cancel.disabled = !coordinates.length && activePointerId === null;
    };
    const createToolbar = () => {
        if (toolbar === false || (!navigation && !drawing)) return;
        const options = toolbar && typeof toolbar === 'object' ? toolbar : {};
        const labels = {
            navigate: 'Navigate',
            draw: 'Draw',
            undo: 'Undo',
            clear: 'Clear',
            cancel: 'Cancel',
            ...options.labels,
        };
        toolbarElement = document.createElement('div');
        toolbarElement.className = `globe-toolbar${options.position ? ` globe-toolbar-${options.position}` : ''}`;
        if (options.className) toolbarElement.classList.add(...options.className.split(/\s+/).filter(Boolean));
        toolbarElement.setAttribute('role', 'toolbar');
        toolbarElement.setAttribute('aria-label', options.label ?? 'Globe tools');
        const actions = [
            ...(navigation ? ['navigate'] : []),
            ...(drawing ? ['draw', 'undo', 'clear', 'cancel'] : []),
        ];
        for (const name of actions) {
            const button = document.createElement('button');
            button.type = 'button';
            button.className = 'globe-toolbar-button';
            button.textContent = labels[name];
            button.dataset.globeAction = name;
            button.setAttribute('aria-label', labels[name]);
            if (name === 'navigate' || name === 'draw') button.setAttribute('aria-pressed', 'false');
            button.addEventListener('click', () => {
                if (name === 'navigate' || name === 'draw') setMode(name);
                else if (name === 'undo') undo();
                else if (name === 'clear') clear();
                else if (name === 'cancel') cancelDrawing();
            });
            buttons[name] = button;
            toolbarElement.append(button);
        }
        toolbarElement.addEventListener('pointerdown', (event) => event.stopPropagation());
        canvas.parentElement.append(toolbarElement);
    };
    const cleanup = () => {
        canvas.removeEventListener('pointerdown', onPointerDown);
        canvas.removeEventListener('pointermove', onPointerMove);
        canvas.removeEventListener('pointerup', onPointerEnd);
        canvas.removeEventListener('pointercancel', onPointerEnd);
        canvas.removeEventListener('lostpointercapture', onPointerEnd);
        canvas.removeEventListener('dblclick', onDoubleClick);
        canvas.removeEventListener('contextmenu', onContextMenu);
        canvas.removeEventListener('wheel', onWheel);
        scrollTarget?.removeEventListener('scroll', onPageScroll);
        map.off('dragstart', onMapDragStart);
        map.off('zoomstart', onMapZoomStart);
        toolbarElement?.remove();
    };

    canvas.addEventListener('pointerdown', onPointerDown);
    canvas.addEventListener('pointermove', onPointerMove);
    canvas.addEventListener('pointerup', onPointerEnd);
    canvas.addEventListener('pointercancel', onPointerEnd);
    canvas.addEventListener('lostpointercapture', onPointerEnd);
    canvas.addEventListener('dblclick', onDoubleClick);
    canvas.addEventListener('contextmenu', onContextMenu);
    canvas.addEventListener('wheel', onWheel, {passive: false});
    scrollTarget?.addEventListener('scroll', onPageScroll, {passive: true});
    map.on('dragstart', onMapDragStart);
    map.on('zoomstart', onMapZoomStart);
    createToolbar();
    if (navigation || drawing) setMode(mode);
    else {
        map.dragPan.disable();
        map.doubleClickZoom.disable();
    }
    map.on('remove', cleanup);

    return {
        features: () => [renderFeature(selectedArea), renderFeature(traceFeature)].filter(Boolean),
        setMode,
        getMode: () => mode,
        undo,
        clear,
        cancelDrawing,
        getIntentState: () => intent.getState(),
    };
}

export function createGlobe({container, tree, place = null, area = null, onAreaChange = null, waterColor = '#2f6fb3', regionColors, regionPalette,
    navigation = true, drawing = false, toolbar = false, initialMode = 'navigate', interactionIntent = {}}) {
    const map = new maplibregl.Map({
        container,
        center: [15, 30],
        zoom: 1.5,
        minZoom: 1.5,
        attributionControl: false,
        dragRotate: false,
        maxPitch: 0,
        cooperativeGestures: true,
        style: {
            version: 8,
            projection: {type: 'globe'},
            sources: {},
            layers: [{id: 'water', type: 'background', paint: {'background-color': waterColor}}],
        },
    });

    map.scrollZoom.disable();
    map.touchZoomRotate.disableRotation();
    map.keyboard.disableRotation();
    const areaState = createAreaState(area);
    const interactions = createInteractionController(map, {
        areaState,
        onAreaChange,
        navigation,
        drawing,
        toolbar,
        initialMode,
        interactionIntent,
    });

    const toFeatures = () =>
        [...tree.regions.values()]
            .filter((r) => r.rings.length > 0)
            .map((r) => {
                const depth = tree.depth(r.id);
                const colorIndex = regionColors.get(r.id);
                const color = regionPalette[colorIndex];
                if (typeof color !== 'string') throw new Error(`Saknar färgpalett för regionen: ${r.id}`);
                return {
                    type: 'Feature',
                    properties: {id: r.id, depth, color},
                    geometry: regionToGeometry(tree.points, r),
                };
            });

    // Ett lager per djupnivå: lagerordningen avgör vad som ligger överst (inte djupbufferten),
    // så föräldrar och barn kan inte z-fighta. Lagren läggs alltid under ritlagret.
    const ensureDepthLayers = () => {
        let maxDepth = 0;
        for (const id of tree.regions.keys()) maxDepth = Math.max(maxDepth, tree.depth(id));
        for (let d = 0; d <= maxDepth; d++) {
            const layerId = `regions-fill-${d}`;
            if (map.getLayer(layerId)) continue;
            map.addLayer({
                id: layerId,
                type: 'fill',
                source: 'regions',
                filter: ['==', ['get', 'depth'], d],
                paint: {'fill-color': ['get', 'color']},
            }, 'area-drawing-fill');
        }
        return maxDepth;
    };

    // Alla regioner ligger i källan; vilka som syns styrs av ett filter (billigt, ingen omtile:ning).
    let visibleKey = '';
    const updateVisibility = (force = false) => {
        if (!map.getSource('regions') || !map.getLayer('area-drawing-fill')) return;
        const ids = tree.visibleRegions(map.getZoom()).map((r) => r.id);
        const key = ids.join('|');
        if (!force && key === visibleKey) return;
        visibleKey = key;
        const maxDepth = ensureDepthLayers();
        for (let d = 0; d <= maxDepth; d++) {
            map.setFilter(`regions-fill-${d}`, [
                'all',
                ['==', ['get', 'depth'], d],
                ['in', ['get', 'id'], ['literal', ids]],
            ]);
        }
    };

    const draw = () => {
        map.getSource('regions')?.setData({type: 'FeatureCollection', features: toFeatures()});
        updateVisibility(true);
    };

    map.on('load', () => {
        map.addSource('area-drawing', {
            type: 'geojson',
            data: {type: 'FeatureCollection', features: interactions.features()},
        });
        map.addSource('regions', {
            type: 'geojson',
            data: {type: 'FeatureCollection', features: []},
            maxzoom: 9,
            buffer: 256,
            tolerance: 0.75,
        });
        // Ritlagren läggs först så att regionlagren (skapade i draw) hamnar under dem.
        // Vanlig fill i stället för fill-extrusion: ingen z-fighting mot landytorna.
        map.addLayer({
            id: 'area-drawing-fill',
            type: 'fill',
            source: 'area-drawing',
            paint: {'fill-color': '#ed3434', 'fill-opacity': 0.28},
        });
        map.addLayer({
            id: 'area-drawing-outline',
            type: 'line',
            source: 'area-drawing',
            paint: {'line-color': '#ed3434', 'line-width': 3},
        });
        map.addLayer({
            id: 'area-drawing-start',
            type: 'circle',
            source: 'area-drawing',
            filter: ['==', ['get', 'role'], 'start'],
            paint: {
                'circle-radius': ['case', ['boolean', ['get', 'closeTarget'], false], 8, 6],
                'circle-color': ['case', ['boolean', ['get', 'closeTarget'], false], '#16a34a', '#ffffff'],
                'circle-stroke-color': '#172033',
                'circle-stroke-width': 2,
            },
        });
        draw();
        if (place) focusPlace(map, tree, place, {duration: 0});
    });

    map.on('zoom', () => updateVisibility());
    const unsubscribe = tree.onChange(draw);
    map.on('remove', unsubscribe); // städa när kartan tas bort
    return {map, interactions};
}