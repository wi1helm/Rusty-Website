// Modulen "globe": ange en plats var som helst i frontend och få en karta.
//
//   import { mountGlobe, mountAll } from '/assets/js/globe/index.js';
//   mountGlobe(document.getElementById('karta'), { place: 'sverige' });
//   mountAll();   // monterar alla  <div data-globe data-place="sverige">  /  data-place="18.07,59.33"
//
// Elementet behöver en höjd i CSS. MapLibre GL JS laddas av globe.js som ES-modul.
// Världen (punkter + regionträd) laddas en gång och delas av alla glober på sidan.

import {RegionTree} from './region-tree.js';
import {createGlobe, focusPlace} from './globe.js';
import {addCustomRegions} from './custom-regions.js';
import {createAreaState} from './drawing-geometry.js';

let worldPromise = null;
let stylesPromise = null;

function loadStyles() {
    if (!stylesPromise) {
        stylesPromise = new Promise((resolve) => {
            if (document.querySelector('[data-globe-styles]')) {
                resolve();
                return;
            }
            const link = document.createElement('link');
            link.rel = 'stylesheet';
            link.href = '/assets/css/globe.css';
            link.dataset.globeStyles = '';
            link.addEventListener('load', resolve, {once: true});
            link.addEventListener('error', resolve, {once: true});
            document.head.append(link);
        });
    }
    return stylesPromise;
}

/** Laddar punkter + regionträd en gång. Returnerar det delade RegionTree. */
async function loadWorld() {
    if (!worldPromise) {
        worldPromise = Promise.all([
            import('./world-points.js'),
            import('./world-regions.js'),
            import('./landscape-points.js'),
            import('./landscape-regions.js'),
            import('./region-colors.js'),
        ]).then(([
                     {points: worldPoints},
                     {regions: worldRegions},
                     {points: landscapePoints},
                     {regions: landscapeRegions},
                     {regionColors, regionPalette},
                 ]) => {
            const offset = worldPoints.length;

            const adjustedLandscapeRegions = Object.fromEntries(
                Object.entries(landscapeRegions).map(([id, region]) => [
                    id,
                    {
                        ...region,
                        rings: region.rings.map(ring =>
                            ring.map(pointId => pointId + offset)
                        ),
                    },
                ])
            );

            const tree = new RegionTree({
                points: [...worldPoints, ...landscapePoints],
                regions: {
                    ...worldRegions,
                    ...adjustedLandscapeRegions,
                },
            });

            addCustomRegions(tree);

            for (const id of tree.regions.keys()) {
                const color = regionColors.get(id);
                if (!Number.isInteger(color) || typeof regionPalette[color] !== 'string') {
                    throw new Error(`Saknar förgenererad färg för regionen: ${id}`);
                }
            }

            return {tree, regionColors, regionPalette};
        });
    }

    return worldPromise;
}

/**
 * @param {HTMLElement|string} container
 * @param {{place?: string | [number, number], area?: {type: 'Polygon', coordinates: number[][][]}, onAreaChange?: (area: {type: 'Polygon', coordinates: number[][][]} | null) => void, navigation?: boolean, drawing?: boolean, toolbar?: boolean | {position?: string, className?: string, label?: string, labels?: Object<string, string>}, initialMode?: 'navigate' | 'draw', waterColor?: string, interactionIntent?: boolean | {enabled?: boolean, threshold?: number, decayMs?: number, scoreCap?: number, pointerActivityMs?: number, wheelCorrelationMs?: number, wheelZoomSensitivity?: number, weights?: Object<string, number>, debug?: boolean, onStateChange?: (state: Object) => void}} opts
 *        place = region-id eller [lon, lat]; area = sparad GeoJSON-geometri
 */
export async function mountGlobe(container, {
    place = null,
    area = null,
    onAreaChange = null,
    navigation = true,
    drawing = false,
    toolbar = drawing,
    initialMode = 'navigate',
    waterColor,
    interactionIntent = {},
} = {}) {
    const [{tree, regionColors, regionPalette}] = await Promise.all([loadWorld(), loadStyles()]);
    const areaState = createAreaState(area);
    const {map, interactions} = createGlobe({
        container,
        tree,
        place,
        area: areaState.get(),
        navigation,
        drawing,
        toolbar,
        initialMode,
        interactionIntent,
        waterColor,
        onAreaChange: geometry => {
            if (geometry) areaState.set(geometry);
            else areaState.clear();
            onAreaChange?.(areaState.get());
        },
        regionColors,
        regionPalette,
    });
    return {
        map,
        tree,
        show: (p, opts) => focusPlace(map, tree, p, opts),
        setMode: mode => interactions.setMode(mode),
        getMode: () => interactions.getMode(),
        undo: () => interactions.undo(),
        clear: () => interactions.clear(),
        cancelDrawing: () => interactions.cancelDrawing(),
        getInteractionIntent: () => interactions.getIntentState(),
        getArea: () => areaState.get(),
        destroy: () => map.remove(),
    };
}

function parsePlace(text) {
    if (!text) return null;
    const parts = text.split(',').map(Number);
    return parts.length === 2 && parts.every(Number.isFinite) ? parts : text;
}

export function mountAll(root = document) {
    return Promise.all(
        [...root.querySelectorAll('[data-globe]')].map((el) => mountGlobe(el, {
            place: parsePlace(el.dataset.place),
            navigation: el.dataset.navigation !== 'false',
            drawing: el.dataset.drawing === 'true',
            toolbar: el.dataset.toolbar === 'false' ? false : undefined,
        })),
    );
}

export {RegionTree} from './region-tree.js';