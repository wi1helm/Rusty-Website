import {createCanvasRenderer} from "./canvas_renderer.js";
import {traceToPolygon} from "./drawing_geometry.js";
import {createGlobeProjection, clampGlobeZoom} from "./projection.js";
import {copyGlobeView, MAX_GLOBE_ZOOM, MIN_GLOBE_ZOOM} from "./view_state.js";
import {createGlobeWheelAction} from "./wheel_action.js";
import {WheelZoomCooldown} from "./wheel_zoom.js";
import {translate} from "../shared/locale.js";

const DEFAULT_CENTER = [15, 30];
const DRAWING_CLOSURE_RADIUS = 48;
const DRAWING_CLOSURE_DIRECTION_COSINE = Math.cos(Math.PI / 4);
const MAX_CANVAS_DIMENSION = 4096;
const MAX_DEVICE_PIXEL_RATIO = 2;

function normalizedLongitude(longitude) {
    return ((longitude + 180) % 360 + 360) % 360 - 180;
}

function isWithinDrawingClosure(position, startPosition) {
    return Boolean(position && startPosition)
        && Math.hypot(position[0] - startPosition[0], position[1] - startPosition[1]) <= DRAWING_CLOSURE_RADIUS;
}

function isMovingTowardClosure(position, previous, startPosition) {
    if (!position || !previous || !startPosition) return false;
    const movement = [position[0] - previous[0], position[1] - previous[1]];
    const movementLength = Math.hypot(...movement);
    if (!movementLength) return false;
    let target = [startPosition[0] - position[0], startPosition[1] - position[1]];
    let targetLength = Math.hypot(...target);
    if (!targetLength) {
        target = [startPosition[0] - previous[0], startPosition[1] - previous[1]];
        targetLength = Math.hypot(...target);
    }
    return targetLength > 0
        && (movement[0] * target[0] + movement[1] * target[1]) / (movementLength * targetLength)
            >= DRAWING_CLOSURE_DIRECTION_COSINE;
}

function clampLatitude(latitude) {
    return Math.max(-89.999999, Math.min(89.999999, latitude));
}

function distanceBetween(first, second) {
    return Math.hypot(first[0] - second[0], first[1] - second[1]);
}

function boundsCenter(bounds) {
    return [(bounds[0][0] + bounds[1][0]) / 2, (bounds[0][1] + bounds[1][1]) / 2];
}

export function boundsForPlace(tree, place) {
    const regionBounds = typeof place === "string" ? tree.bounds(place) : null;
    if (regionBounds) return regionBounds;
    if (typeof place !== "string" || !["sverige", "sweden"].includes(place.toLowerCase())) return null;

    const children = tree.children(tree.rootId);
    if (!children.length) return null;
    const bounds = children.map(({id}) => tree.bounds(id)).filter(Boolean);
    if (!bounds.length) return null;
    return [
        [Math.min(...bounds.map((region) => region[0][0])), Math.min(...bounds.map((region) => region[0][1]))],
        [Math.max(...bounds.map((region) => region[1][0])), Math.max(...bounds.map((region) => region[1][1]))],
    ];
}

export function createCanvasGlobe({
    container,
    tree,
    geo,
    areaState,
    onAreaChange,
    waterColor,
    regionColors,
    regionPalette,
    interactionRegions,
    navigation = true,
    drawing = false,
    toolbar = false,
    initialMode = "navigate",
    wheelZoomCooldownMs = 500,
    view = null,
    place = null,
    loadWorldDetail = null,
}) {
    if (typeof container === "string") container = globalThis.document?.querySelector(container);
    if (!container) throw new Error("Globe container was not found");

    const document = container.ownerDocument;
    const canvas = document.createElement("canvas");
    canvas.className = "globe-canvas";
    canvas.setAttribute("aria-hidden", "true");
    canvas.style.touchAction = "none";
    container.append(canvas);
    const context = canvas.getContext("2d", {alpha: true, desynchronized: true});
    if (!context) {
        canvas.remove();
        throw new Error("Canvas 2D rendering is unavailable in this browser");
    }

    let viewState = copyGlobeView(view) ?? {center: [...DEFAULT_CENTER], zoom: MIN_GLOBE_ZOOM};
    const renderer = createCanvasRenderer({
        geo,
        tree,
        regionColors,
        regionPalette,
        waterColor,
        loadWorldDetail,
        interactionRegions,
        onWorldDetailReady: requestRender,
    });
    const listeners = new Map();
    const activePointers = new Map();
    const zoomCooldown = new WheelZoomCooldown({cooldownMs: wheelZoomCooldownMs});
    const scrollTarget = canvas.ownerDocument?.defaultView;
    let mode = initialMode === "draw" && drawing ? "draw" : navigation ? "navigate" : drawing ? "draw" : "navigate";
    let drawingPointer = null;
    let panPointer = null;
    let gesture = null;
    let lastPointerPosition = null;
    let traceCoordinates = [];
    let traceStart = null;
    let lastTracePosition = null;
    let traceFeature = null;
    let closeTarget = false;
    let history = [];
    let animationFrame = 0;
    let renderFrame = 0;
    let disposed = false;
    let didLoad = false;
    let toolbarElement = null;
    let resizeObserver = null;
    let width = 0;
    let height = 0;
    let pixelRatio = 1;

    const fire = (type, event = {}) => {
        for (const listener of listeners.get(type) ?? []) listener({...event, target: map});
    };
    const setView = ({center = viewState.center, zoom = viewState.zoom}, shouldRender = true) => {
        viewState = {
            center: [normalizedLongitude(center[0]), clampLatitude(center[1])],
            zoom: clampGlobeZoom(zoom),
        };
        if (shouldRender) requestRender();
    };
    const projectionForView = () => createGlobeProjection(geo, {
        center: viewState.center,
        zoom: viewState.zoom,
        width: Math.max(1, width),
        height: Math.max(1, height),
        precision: pixelRatio > 1 ? 0.6 : 0.4,
    });
    const resizeCanvas = () => {
        const bounds = container.getBoundingClientRect();
        width = Math.max(0, bounds.width || container.clientWidth || 0);
        height = Math.max(0, bounds.height || container.clientHeight || 0);
        if (!width || !height) return false;
        const requestedRatio = Math.min(MAX_DEVICE_PIXEL_RATIO, globalThis.devicePixelRatio || 1);
        pixelRatio = Math.min(requestedRatio, MAX_CANVAS_DIMENSION / width, MAX_CANVAS_DIMENSION / height);
        const backingWidth = Math.max(1, Math.round(width * pixelRatio));
        const backingHeight = Math.max(1, Math.round(height * pixelRatio));
        if (canvas.width !== backingWidth || canvas.height !== backingHeight) {
            canvas.width = backingWidth;
            canvas.height = backingHeight;
        }
        context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
        return true;
    };
    const render = () => {
        if (disposed || !resizeCanvas()) return;
        try {
            const projection = projectionForView();
            renderer.draw({
                context,
                projection,
                center: viewState.center,
                zoom: viewState.zoom,
                selectedArea: areaState.get(),
                traceFeature,
                traceStart: traceCoordinates[0] ?? null,
                closeTarget,
                width,
                height,
                interactionActive: Boolean(gesture || drawingPointer !== null || panPointer !== null || animationFrame),
            });
            if (!didLoad) {
                didLoad = true;
                fire("load");
            }
        } catch (error) {
            fire("error", {error});
        }
    };
    function requestRender() {
        if (disposed || renderFrame) return;
        renderFrame = requestAnimationFrame(() => {
            renderFrame = 0;
            render();
        });
    }
    const pointAtEvent = (event) => {
        const bounds = canvas.getBoundingClientRect();
        return [event.clientX - bounds.left, event.clientY - bounds.top];
    };
    const geographicAt = (position) => {
        const coordinate = projectionForView().invert(position);
        if (!coordinate) return null;
        return [normalizedLongitude(coordinate[0]), coordinate[1]];
    };
    const map = {
        on(type, listener) {
            if (!listeners.has(type)) listeners.set(type, new Set());
            listeners.get(type).add(listener);
            if (type === "load" && didLoad) queueMicrotask(() => listener({target: map}));
            return map;
        },
        once(type, listener) {
            const onceListener = (event) => {
                map.off(type, onceListener);
                listener(event);
            };
            return map.on(type, onceListener);
        },
        off(type, listener) {
            listeners.get(type)?.delete(listener);
            return map;
        },
        loaded: () => didLoad,
        getCanvas: () => canvas,
        getContainer: () => container,
        getCenter: () => ({lng: viewState.center[0], lat: viewState.center[1]}),
        getZoom: () => viewState.zoom,
        project(coordinate) {
            const point = projectionForView().project(coordinate);
            return point ? {x: point[0], y: point[1]} : null;
        },
        unproject(point) {
            const coordinate = geographicAt(point);
            return coordinate ? {lng: coordinate[0], lat: coordinate[1]} : null;
        },
        cameraForBounds(bounds, options = {}) {
            const center = boundsCenter(bounds);
            const padding = options.padding ?? 40;
            const longitudeSpan = Math.max(0.001, Math.abs(bounds[1][0] - bounds[0][0])
                * Math.cos(center[1] * Math.PI / 180) * Math.PI / 180);
            const latitudeSpan = Math.max(0.001, Math.abs(bounds[1][1] - bounds[0][1]) * Math.PI / 180);
            const scale = Math.min(
                Math.max(1, width - padding * 2) / longitudeSpan,
                Math.max(1, height - padding * 2) / latitudeSpan,
            );
            const baseScale = Math.max(1, Math.min(width, height) * 0.46);
            const zoom = MIN_GLOBE_ZOOM + Math.log2(Math.max(1, scale / baseScale));
            return {center, zoom: Math.min(options.maxZoom ?? MAX_GLOBE_ZOOM, clampGlobeZoom(zoom))};
        },
        jumpTo(camera) {
            cancelAnimationFrame(animationFrame);
            animationFrame = 0;
            setView(camera);
            return map;
        },
        flyTo(camera) {
            animateTo(camera, camera.duration ?? 800);
            return map;
        },
        zoomTo(zoom, options = {}) {
            return options.duration === 0 ? map.jumpTo({zoom}) : map.flyTo({zoom, duration: options.duration});
        },
        panBy(offset) {
            rotateBy(-offset[0], -offset[1]);
            return map;
        },
        fitBounds(bounds, options = {}) {
            const camera = map.cameraForBounds(bounds, options);
            if (options.duration === 0) map.jumpTo(camera);
            else map.flyTo({...camera, duration: options.duration});
            return map;
        },
        resize() {
            requestRender();
            return map;
        },
        remove() {
            if (disposed) return;
            disposed = true;
            cancelAnimationFrame(animationFrame);
            cancelAnimationFrame(renderFrame);
            resizeObserver?.disconnect();
            if (!resizeObserver) globalThis.removeEventListener?.("resize", requestRender);
            scrollTarget?.removeEventListener("scroll", onPageScroll);
            for (const [type, handler, options] of eventHandlers) canvas.removeEventListener(type, handler, options);
            renderer.destroy();
            toolbarElement?.remove();
            canvas.remove();
            fire("remove");
            listeners.clear();
        },
    };

    function animateTo(camera, duration) {
        cancelAnimationFrame(animationFrame);
        const start = {...viewState, center: [...viewState.center]};
        const target = {
            center: camera.center ?? viewState.center,
            zoom: clampGlobeZoom(camera.zoom ?? viewState.zoom),
        };
        if (duration <= 0) {
            setView(target);
            return;
        }
        const interpolateCenter = geo.geoInterpolate(start.center, target.center);
        let startedAt = null;
        const step = (time) => {
            if (disposed) return;
            if (startedAt === null) startedAt = time;
            const progress = Math.min(1, (time - startedAt) / duration);
            const eased = 1 - (1 - progress) ** 3;
            setView({
                center: interpolateCenter(eased),
                zoom: start.zoom + (target.zoom - start.zoom) * eased,
            }, false);
            render();
            if (progress < 1) animationFrame = requestAnimationFrame(step);
            else animationFrame = 0;
        };
        animationFrame = requestAnimationFrame(step);
    }

    function rotateBy(deltaX, deltaY) {
        const scale = projectionForView().scale;
        const latitude = viewState.center[1] * Math.PI / 180;
        const nextLatitude = clampLatitude(viewState.center[1] + deltaY / scale * 180 / Math.PI);
        const longitudeScale = Math.max(0.05, Math.cos(latitude));
        setView({
            center: [viewState.center[0] - deltaX / (scale * longitudeScale) * 180 / Math.PI, nextLatitude],
            zoom: viewState.zoom,
        });
    }

    const drawingFeature = (closed = false) => {
        if (traceCoordinates.length < 2) return null;
        const coordinates = closed ? [...traceCoordinates, traceCoordinates[0]] : traceCoordinates;
        return {type: "Feature", properties: {}, geometry: {type: "LineString", coordinates}};
    };
    const updateDrawing = () => {
        traceFeature = drawingFeature(closeTarget);
        requestRender();
        updateToolbar();
    };
    const pushHistory = (geometry) => {
        history = [...history, geometry].slice(-30);
    };
    const selectRegionAt = (position) => {
        const coordinate = geographicAt(position);
        if (!coordinate) return false;
        const regionId = renderer.pickRegion(coordinate, viewState.zoom);
        if (!regionId) return false;
        const geometry = renderer.geometryForRegion(regionId);
        if (!geometry) return false;
        pushHistory(areaState.get());
        if (!areaState.set(geometry)) return false;
        zoomCooldown.recordDrawingComplete();
        onAreaChange?.(areaState.get());
        requestRender();
        updateToolbar();
        return true;
    };
    const finishDrawing = () => {
        const polygon = traceToPolygon(traceCoordinates);
        if (!polygon) return false;
        pushHistory(areaState.get());
        areaState.set(polygon.geometry);
        zoomCooldown.recordDrawingComplete();
        traceCoordinates = [];
        traceStart = null;
        lastTracePosition = null;
        lastPointerPosition = null;
        traceFeature = null;
        closeTarget = false;
        onAreaChange?.(areaState.get());
        updateDrawing();
        return true;
    };
    const cancelDrawing = () => {
        traceCoordinates = [];
        traceStart = null;
        lastTracePosition = null;
        lastPointerPosition = null;
        traceFeature = null;
        closeTarget = false;
        updateDrawing();
    };
    const clear = () => {
        if (areaState.get()) pushHistory(areaState.get());
        areaState.clear();
        cancelDrawing();
        onAreaChange?.(null);
        updateToolbar();
    };
    const undo = () => {
        if (!history.length) return false;
        const previousArea = history.pop();
        if (previousArea) areaState.set(previousArea);
        else areaState.clear();
        onAreaChange?.(areaState.get());
        requestRender();
        updateToolbar();
        return true;
    };
    const setMode = (nextMode) => {
        if (!(["navigate", "draw"].includes(nextMode))
            || (nextMode === "navigate" && !navigation)
            || (nextMode === "draw" && !drawing)) return false;
        if (nextMode !== mode) cancelDrawing();
        mode = nextMode;
        canvas.dataset.mode = mode;
        updateToolbar();
        return true;
    };
    const updateToolbar = () => {
        for (const [name, button] of Object.entries(buttons)) {
            if (name === "navigate" || name === "draw") {
                button.setAttribute("aria-pressed", String(mode === name));
                button.classList.toggle("is-active", mode === name);
            }
        }
        if (buttons.clear) buttons.clear.disabled = !areaState.get() && !traceCoordinates.length;
        if (buttons.undo) buttons.undo.disabled = !history.length;
    };
    const buttons = {};
    const createToolbar = () => {
        if (toolbar === false || (!navigation && !drawing)) return;
        const options = toolbar && typeof toolbar === "object" ? toolbar : {};
        const labels = {
            navigate: translate("globe.navigate", "Navigate"),
            draw: translate("globe.draw", "Draw"),
            clear: translate("globe.clear", "Clear"),
            ...options.labels,
        };
        toolbarElement = document.createElement("div");
        toolbarElement.className = `globe-toolbar${options.position ? ` globe-toolbar-${options.position}` : ""}`;
        if (options.className) toolbarElement.classList.add(...options.className.split(/\s+/).filter(Boolean));
        toolbarElement.setAttribute("role", "toolbar");
        toolbarElement.setAttribute("aria-label", options.label ?? translate("globe.toolbarLabel", "Globe tools"));
        const actions = [...(navigation ? ["navigate"] : []), ...(drawing ? ["draw", "undo", "clear"] : [])];
        for (const name of actions) {
            const button = document.createElement("button");
            button.type = "button";
            button.className = "globe-toolbar-button";
            button.textContent = labels[name] ?? name;
            button.dataset.globeAction = name;
            button.setAttribute("aria-label", labels[name] ?? name);
            if (name === "navigate" || name === "draw") button.setAttribute("aria-pressed", "false");
            button.addEventListener("click", () => {
                if (name === "navigate" || name === "draw") setMode(name);
                else if (name === "undo") undo();
                else if (name === "clear") clear();
            });
            buttons[name] = button;
            toolbarElement.append(button);
        }
        toolbarElement.addEventListener("pointerdown", (event) => event.stopPropagation());
        container.append(toolbarElement);
    };

    const addDrawingCoordinate = (event, position, force = false) => {
        if (!force && lastTracePosition && distanceBetween(position, lastTracePosition) < 6) return;
        const coordinate = geographicAt(position);
        if (!coordinate) return;
        const last = traceCoordinates.at(-1);
        if (last && last[0] === coordinate[0] && last[1] === coordinate[1]) return;
        traceCoordinates.push(coordinate);
        lastTracePosition = position;
        updateDrawing();
    };
    const updatePinch = () => {
        const points = [...activePointers.values()];
        if (points.length < 2 || gesture?.type !== "pinch") return;
        const distance = distanceBetween(points[0], points[1]);
        if (!gesture.distance || !distance) return;
        setView({center: gesture.center, zoom: gesture.zoom + Math.log2(distance / gesture.distance)});
    };
    const onPointerDown = (event) => {
        if (event.pointerType === "touch") {
            activePointers.set(event.pointerId, [event.clientX, event.clientY]);
            if (activePointers.size === 2) {
                cancelDrawing();
                const points = [...activePointers.values()];
                gesture = {type: "pinch", distance: distanceBetween(points[0], points[1]), zoom: viewState.zoom, center: [...viewState.center]};
                canvas.setPointerCapture(event.pointerId);
                event.preventDefault();
                return;
            }
        }
        if (event.button === 2 && drawing && mode === "draw") {
            panPointer = event.pointerId;
            gesture = {type: "pan", position: pointAtEvent(event)};
            canvas.setPointerCapture(event.pointerId);
            event.preventDefault();
            return;
        }
        if (event.button !== 0) return;
        if (mode === "draw" && drawing) {
            const position = pointAtEvent(event);
            const coordinate = geographicAt(position);
            if (!coordinate) return;
            drawingPointer = event.pointerId;
            if (!traceCoordinates.length) traceStart = position;
            lastPointerPosition = position;
            addDrawingCoordinate(event, position, true);
        } else if (mode === "navigate" && navigation) {
            gesture = {type: "rotate", position: pointAtEvent(event), pointerId: event.pointerId};
        } else return;
        canvas.setPointerCapture(event.pointerId);
        event.preventDefault();
    };
    const onPointerMove = (event) => {
        if (event.pointerType === "touch" && activePointers.has(event.pointerId)) {
            activePointers.set(event.pointerId, [event.clientX, event.clientY]);
            if (activePointers.size > 1) {
                updatePinch();
                event.preventDefault();
                return;
            }
        }
        const position = pointAtEvent(event);
        if (event.pointerId === drawingPointer) {
            const previousPosition = lastPointerPosition;
            addDrawingCoordinate(event, position);
            const previousCloseTarget = closeTarget;
            closeTarget = traceCoordinates.length >= 3
                && isWithinDrawingClosure(position, traceStart)
                && isMovingTowardClosure(position, previousPosition, traceStart);
            lastPointerPosition = position;
            if (closeTarget && finishDrawing()) {
                drawingPointer = null;
                canvas.releasePointerCapture?.(event.pointerId);
            } else if (closeTarget !== previousCloseTarget) updateDrawing();
            event.preventDefault();
            return;
        }
        if (event.pointerId === panPointer || gesture?.type === "rotate" && gesture.pointerId === event.pointerId) {
            const previous = gesture.position;
            const deltaX = position[0] - previous[0];
            const deltaY = position[1] - previous[1];
            if (gesture.type === "rotate" && distanceBetween(previous, position) > 3) gesture.moved = true;
            gesture.position = position;
            rotateBy(deltaX, deltaY);
            event.preventDefault();
        }
    };
    const onPointerEnd = (event) => {
        if (gesture?.type === "rotate" && gesture.pointerId === event.pointerId && !gesture.moved
            && mode === "navigate" && drawing) selectRegionAt(pointAtEvent(event));
        activePointers.delete(event.pointerId);
        if (event.pointerId === drawingPointer) {
            drawingPointer = null;
            cancelDrawing();
        }
        if (event.pointerId === panPointer) panPointer = null;
        if (gesture?.type === "pinch" && activePointers.size === 1) {
            const [[pointerId, clientPosition]] = activePointers.entries();
            const bounds = canvas.getBoundingClientRect();
            gesture = {type: "rotate", pointerId, position: [clientPosition[0] - bounds.left, clientPosition[1] - bounds.top], moved: true};
        } else if (gesture?.pointerId === event.pointerId || gesture?.type === "pinch" && activePointers.size === 0) {
            gesture = null;
        }
        if (canvas.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
        requestRender();
    };
    const onWheel = createGlobeWheelAction({
        canvas,
        map,
        zoomCooldown,
        canZoom: () => navigation && mode === "navigate" && !areaState.get(),
    });
    const onPageScroll = () => zoomCooldown.recordPageScroll();
    const onDoubleClick = (event) => {
        if (!navigation || mode !== "navigate") return;
        const location = geographicAt(pointAtEvent(event));
        if (!location) return;
        map.flyTo({center: location, zoom: Math.min(MAX_GLOBE_ZOOM, viewState.zoom + 1), duration: 250});
        event.preventDefault();
    };
    const onContextMenu = (event) => event.preventDefault();
    const eventHandlers = [
        ["pointerdown", onPointerDown],
        ["pointermove", onPointerMove],
        ["pointerup", onPointerEnd],
        ["pointercancel", onPointerEnd],
        ["lostpointercapture", onPointerEnd],
        ["wheel", onWheel, {passive: false}],
        ["dblclick", onDoubleClick],
        ["contextmenu", onContextMenu],
    ];
    for (const [type, handler, options] of eventHandlers) canvas.addEventListener(type, handler, options);
    scrollTarget?.addEventListener("scroll", onPageScroll, {passive: true});
    if (typeof ResizeObserver === "function") {
        resizeObserver = new ResizeObserver(requestRender);
        resizeObserver.observe(container);
    } else {
        globalThis.addEventListener?.("resize", requestRender);
    }
    const unsubscribe = tree.onChange(() => {
        renderer.refreshFeatures();
        requestRender();
    });
    map.on("remove", unsubscribe);
    createToolbar();
    if (navigation || drawing) setMode(mode);

    if (!copyGlobeView(view)) {
        if (Array.isArray(place)) {
            const bounds = [[place[0] - 0.01, place[1] - 0.01], [place[0] + 0.01, place[1] + 0.01]];
            setView(map.cameraForBounds(bounds, {padding: 40, maxZoom: 6}), false);
        } else if (place) {
            const bounds = boundsForPlace(tree, place);
            if (bounds) setView(map.cameraForBounds(bounds, {padding: 40, maxZoom: 6}), false);
        } else if (areaState.get()) {
            const geometry = areaState.get();
            const coordinates = geometry.type === "Polygon"
                ? geometry.coordinates[0]
                : geometry.coordinates.flat(2);
            const longitudes = coordinates.map(([longitude]) => longitude);
            const latitudes = coordinates.map(([, latitude]) => latitude);
            setView(map.cameraForBounds([
                [Math.min(...longitudes), Math.min(...latitudes)],
                [Math.max(...longitudes), Math.max(...latitudes)],
            ], {padding: 40, maxZoom: 8}), false);
        }
    }
    requestRender();

    return {
        map,
        interactions: {
            setMode,
            getMode: () => mode,
            undo,
            clear,
            cancelDrawing,
        },
    };
}

export function focusPlace(map, tree, place, {duration = 800} = {}) {
    let camera = null;
    if (Array.isArray(place)) camera = {center: place, zoom: 4};
    else if (place) {
        const bounds = boundsForPlace(tree, place);
        if (bounds) camera = map.cameraForBounds(bounds, {padding: 40, maxZoom: 6});
    }
    if (!camera) return false;
    if (duration === 0) map.jumpTo(camera);
    else map.flyTo({...camera, duration});
    return true;
}