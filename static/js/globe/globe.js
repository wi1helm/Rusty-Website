// Ritaren. Ritar ett RegionTree på en MapLibre-glob: föräldrar under, barn ovanpå.
// Känner inte till några särskilda regioner. MapLibre GL JS v6 laddas som ES-modul.
import * as maplibregl from '../vendor/maplibre-gl/maplibre-gl.mjs';
import {createAreaState, polygonToFeature, traceToPolygon, unwrapLongitudes} from './drawing_geometry.js';
import {WheelZoomCooldown} from './wheel_zoom.js';
import {copyGlobeView} from './view_state.js';

const MAX_MERCATOR_LATITUDE = 85.0511;
const WHEEL_ZOOM_SENSITIVITY = 250;
const MAX_SURFACE_PROJECTION_ERROR = 1.5;
const PAGE_SCROLL_FACTOR = 0.5;
const DRAWING_CLOSURE_RADIUS = 48;
const DRAWING_CLOSURE_DIRECTION_COSINE = Math.cos(Math.PI / 4);

export function isWithinDrawingClosure(position, startPosition, radius = DRAWING_CLOSURE_RADIUS) {
    return Boolean(position && startPosition)
        && Math.hypot(position[0] - startPosition[0], position[1] - startPosition[1]) <= radius;
}

function isMovingTowardDrawingClosure(position, previousPosition, startPosition) {
    if (!position || !previousPosition || !startPosition) return false;
    const movement = [position[0] - previousPosition[0], position[1] - previousPosition[1]];
    const movementLength = Math.hypot(...movement);
    if (movementLength === 0) return false;

    let towardStart = [startPosition[0] - position[0], startPosition[1] - position[1]];
    let towardStartLength = Math.hypot(...towardStart);
    if (towardStartLength === 0) {
        towardStart = [startPosition[0] - previousPosition[0], startPosition[1] - previousPosition[1]];
        towardStartLength = Math.hypot(...towardStart);
    }
    if (towardStartLength === 0) return false;

    const directionCosine = (movement[0] * towardStart[0] + movement[1] * towardStart[1])
        / (movementLength * towardStartLength);
    return directionCosine >= DRAWING_CLOSURE_DIRECTION_COSINE;
}

function wheelDeltaScale(event, canvas, scrollTarget) {
    if (event.deltaMode === 1) return 16;
    if (event.deltaMode === 2) return scrollTarget?.innerHeight || scrollTarget?.clientHeight || canvas.clientHeight || 800;
    return 1;
}

function findWheelScrollTarget(canvas, horizontal, vertical) {
    const view = canvas.ownerDocument?.defaultView;
    let ancestor = canvas.parentElement;
    while (ancestor) {
        const style = view?.getComputedStyle?.(ancestor);
        const overflowX = style?.overflowX ?? style?.overflow;
        const overflowY = style?.overflowY ?? style?.overflow;
        const canScrollHorizontally = horizontal !== 0 && /^(auto|scroll|overlay)$/.test(overflowX)
            && ancestor.scrollWidth > ancestor.clientWidth;
        const canScrollVertically = vertical !== 0 && /^(auto|scroll|overlay)$/.test(overflowY)
            && ancestor.scrollHeight > ancestor.clientHeight;
        if (canScrollHorizontally || canScrollVertically) return ancestor;
        ancestor = ancestor.parentElement;
    }
    return view;
}

export function createGlobeWheelAction({canvas, map, zoomCooldown, canZoom = () => true}) {
    const pageScrollTarget = canvas.ownerDocument?.defaultView;
    const scrollPage = (event) => {
        const shiftWheelUsesHorizontalAxis = event.shiftKey && event.deltaX === 0;
        const horizontal = event.deltaX + (shiftWheelUsesHorizontalAxis ? event.deltaY : 0);
        const vertical = shiftWheelUsesHorizontalAxis ? 0 : event.deltaY;
        const scrollTarget = findWheelScrollTarget(canvas, horizontal, vertical);
        if (!scrollTarget || typeof scrollTarget.scrollBy !== 'function') return false;
        const scale = wheelDeltaScale(event, canvas, scrollTarget) * PAGE_SCROLL_FACTOR;
        const left = horizontal * scale;
        const top = vertical * scale;
        if (left === 0 && top === 0) return false;

        event.preventDefault();
        scrollTarget.scrollBy({left, top, behavior: 'auto'});
        return true;
    };

    return (event) => {
        if (event.ctrlKey || event.metaKey) return false;
        if ((event.deltaY === 0 && event.deltaX === 0) || event.shiftKey
            || !zoomCooldown.canZoom() || !canZoom()) {
            return scrollPage(event);
        }

        const bounds = canvas.getBoundingClientRect();
        const point = [event.clientX - bounds.left, event.clientY - bounds.top];
        let around;
        let projectedPoint;
        try {
            around = map.unproject(point);
            if (!around || !Number.isFinite(around.lng) || !Number.isFinite(around.lat)
                || around.lat < -90 || around.lat > 90) return scrollPage(event);
            projectedPoint = map.project(around);
        } catch {
            return scrollPage(event);
        }
        if (!projectedPoint || !Number.isFinite(projectedPoint.x) || !Number.isFinite(projectedPoint.y)
            || Math.hypot(projectedPoint.x - point[0], projectedPoint.y - point[1]) > MAX_SURFACE_PROJECTION_ERROR) {
            return scrollPage(event);
        }

        event.preventDefault();
        event.stopPropagation();
        const deltaScale = wheelDeltaScale(event, canvas, pageScrollTarget);
        const delta = event.deltaY * deltaScale;
        map.zoomTo(map.getZoom() - delta / WHEEL_ZOOM_SENSITIVITY, {duration: 0});
        return true;
    };
}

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

function fitArea(map, area) {
    const ring = polygonToFeature(area)?.geometry.coordinates[0]?.slice(0, -1);
    if (!ring?.length) return false;
    const points = unwrapLongitudes(ring);
    const longitudes = points.map(([longitude]) => longitude);
    const latitudes = points.map(([, latitude]) => latitude);
    map.fitBounds([
        [Math.min(...longitudes), Math.min(...latitudes)],
        [Math.max(...longitudes), Math.max(...latitudes)],
    ], {padding: 40, maxZoom: 8, duration: 0});
    return true;
}

export function createInteractionController(map, {
    areaState,
    onAreaChange,
    navigation,
    drawing,
    toolbar,
    initialMode,
    wheelZoomCooldownMs,
}) {
    const canvas = map.getCanvas();
    const scrollTarget = canvas.ownerDocument.defaultView;
    const zoomCooldown = new WheelZoomCooldown({cooldownMs: wheelZoomCooldownMs});
    const listeners = [];
    const listen = (element, type, handler, options) => {
        element.addEventListener(type, handler, options);
        listeners.push(() => element.removeEventListener(type, handler, options));
    };
    const minimumSampleDistance = 4;
    let activePointerId = null;
    let activePanPointerId = null;
    let lastPanPosition = null;
    let startPosition = null;
    let lastPointerPosition = null;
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
        if (!coordinates.length) return false;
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
        return Boolean(polygon);
    };
    const endGesture = () => {
        activePointerId = null;
        lastPointerPosition = null;
        lastSamplePosition = null;
    };
    const releaseGesture = (pointerId) => {
        endGesture();
        if (canvas.hasPointerCapture?.(pointerId)) canvas.releasePointerCapture(pointerId);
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
            canvas.setPointerCapture(event.pointerId);
            return;
        }
        if (event.button !== 0 || activePointerId !== null || activePanPointerId !== null) return;
        event.preventDefault();
        event.stopPropagation();
        activePointerId = event.pointerId;
        const bounds = canvas.getBoundingClientRect();
        lastPointerPosition = [event.clientX - bounds.left, event.clientY - bounds.top];
        lastSamplePosition = null;
        if (!coordinates.length) {
            startPosition = [...lastPointerPosition];
            traceFeature = null;
        }
        canvas.setPointerCapture(event.pointerId);
        updateTrace(event, true);
    };
    const onPointerMove = (event) => {
        if (event.pointerId === activePanPointerId) {
            const dx = event.clientX - lastPanPosition[0];
            const dy = event.clientY - lastPanPosition[1];
            lastPanPosition = [event.clientX, event.clientY];
            map.panBy([-dx, -dy], {duration: 0});
            return;
        }
        if (event.pointerId !== activePointerId) return;
        const bounds = canvas.getBoundingClientRect();
        const position = [event.clientX - bounds.left, event.clientY - bounds.top];
        const movingTowardStart = isMovingTowardDrawingClosure(position, lastPointerPosition, startPosition);
        lastPointerPosition = position;
        const previousCloseTarget = closeTarget;
        updateTrace(event);
        closeTarget = coordinates.length >= 3 && isWithinDrawingClosure(position, startPosition) && movingTowardStart;
        if (closeTarget && coordinates.length >= 3 && setTrace(true)) {
            zoomCooldown.recordDrawingComplete();
            releaseGesture(event.pointerId);
        } else if (closeTarget !== previousCloseTarget) updateDrawing();
    };
    const onPointerEnd = (event) => {
        if (event.pointerId === activePanPointerId) {
            activePanPointerId = null;
            lastPanPosition = null;
            return;
        }
        if (event.pointerId !== activePointerId) return;
        cancelDrawing();
    };
    const onContextMenu = (event) => {
        if (mode === 'draw') event.preventDefault();
    };
    const onWheel = createGlobeWheelAction({canvas, map, zoomCooldown, canZoom: () => !selectedArea});
    const onPageScroll = () => zoomCooldown.recordPageScroll();
    const cancelDrawing = () => {
        const pointerId = activePointerId;
        activePointerId = null;
        if (pointerId !== null && canvas.hasPointerCapture?.(pointerId)) {
            canvas.releasePointerCapture(pointerId);
        }
        coordinates = [];
        traceFeature = null;
        startPosition = null;
        lastPointerPosition = null;
        lastSamplePosition = null;
        closeTarget = false;
        updateDrawing();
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
        if (buttons.clear) buttons.clear.disabled = !selectedArea && !coordinates.length;
    };
    const createToolbar = () => {
        if (toolbar === false || (!navigation && !drawing)) return;
        const options = toolbar && typeof toolbar === 'object' ? toolbar : {};
        const labels = {
            navigate: 'Navigate',
            draw: 'Draw',
            clear: 'Clear',
            ...options.labels,
        };
        toolbarElement = document.createElement('div');
        toolbarElement.className = `globe-toolbar${options.position ? ` globe-toolbar-${options.position}` : ''}`;
        if (options.className) toolbarElement.classList.add(...options.className.split(/\s+/).filter(Boolean));
        toolbarElement.setAttribute('role', 'toolbar');
        toolbarElement.setAttribute('aria-label', options.label ?? 'Globe tools');
        const actions = [
            ...(navigation ? ['navigate'] : []),
            ...(drawing ? ['draw', 'clear'] : []),
        ];
        for (const name of actions) {
            const button = document.createElement('button');
            button.type = 'button';
            button.className = 'globe-toolbar-button';
            button.textContent = labels[name];
            button.dataset.globeAction = name;
            button.setAttribute('aria-label', labels[name]);
            if (name === 'navigate' || name === 'draw') button.setAttribute('aria-pressed', 'false');
            listen(button, 'click', () => {
                if (name === 'navigate' || name === 'draw') setMode(name);
                else if (name === 'clear') clear();
            });
            buttons[name] = button;
            toolbarElement.append(button);
        }
        listen(toolbarElement, 'pointerdown', (event) => event.stopPropagation());
        canvas.parentElement.append(toolbarElement);
    };
    const cleanup = () => {
        for (const removeListener of listeners) removeListener();
        toolbarElement?.remove();
    };

    const canvasListeners = {
        pointerdown: onPointerDown,
        pointermove: onPointerMove,
        pointerup: onPointerEnd,
        pointercancel: onPointerEnd,
        lostpointercapture: onPointerEnd,
        contextmenu: onContextMenu,
        wheel: onWheel,
    };
    for (const [type, handler] of Object.entries(canvasListeners)) {
        listen(canvas, type, handler, type === 'wheel' ? {passive: false} : undefined);
    }
    if (scrollTarget) listen(scrollTarget, 'scroll', onPageScroll, {passive: true});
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
    };
}

export function createGlobe({container, tree, place = null, area = null, onAreaChange = null, waterColor = '#2f6fb3', regionColors, regionPalette,
    navigation = true, drawing = false, toolbar = false, initialMode = 'navigate', wheelZoomCooldownMs = 500, view = null}) {
    const initialView = copyGlobeView(view);
    const map = new maplibregl.Map({
        container,
        center: initialView?.center ?? [15, 30],
        zoom: initialView?.zoom ?? 1.5,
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
        wheelZoomCooldownMs,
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
                'circle-color': '#ffffff',
                'circle-stroke-color': ['case', ['boolean', ['get', 'closeTarget'], false], '#16a34a', '#172033'],
                'circle-stroke-width': ['case', ['boolean', ['get', 'closeTarget'], false], 3, 2],
            },
        });
        draw();
        if (initialView) map.jumpTo(initialView);
        else if (place) focusPlace(map, tree, place, {duration: 0});
        else if (area) fitArea(map, area);
    });

    map.on('zoom', () => updateVisibility());
    const unsubscribe = tree.onChange(draw);
    map.on('remove', unsubscribe); // städa när kartan tas bort
    return {map, interactions};
}