import {regionToGeometry} from "./region_geometry.js";
import {geometryForD3} from "./d3_geometry.js";

const RADIANS_PER_DEGREE = Math.PI / 180;
const BOUNDING_MARGIN = RADIANS_PER_DEGREE;

function vectorFor([longitude, latitude]) {
    const lon = longitude * RADIANS_PER_DEGREE;
    const lat = latitude * RADIANS_PER_DEGREE;
    const latitudeRadius = Math.cos(lat);
    return [latitudeRadius * Math.cos(lon), latitudeRadius * Math.sin(lon), Math.sin(lat)];
}

function ringCap(points, ring) {
    let sumX = 0;
    let sumY = 0;
    let sumZ = 0;
    for (const pointId of ring) {
        const vector = vectorFor(points[pointId]);
        sumX += vector[0];
        sumY += vector[1];
        sumZ += vector[2];
    }
    const sum = [sumX, sumY, sumZ];
    const length = Math.hypot(...sum);
    if (length < 1e-8) return null;

    const centerVector = sum.map((value) => value / length);
    let radius = 0;
    for (const pointId of ring) {
        const vector = vectorFor(points[pointId]);
        const dot = centerVector[0] * vector[0] + centerVector[1] * vector[1] + centerVector[2] * vector[2];
        radius = Math.max(radius, Math.acos(Math.max(-1, Math.min(1, dot))));
    }
    if (radius + BOUNDING_MARGIN >= Math.PI / 2) return null;

    return {
        center: [
            Math.atan2(centerVector[1], centerVector[0]) / RADIANS_PER_DEGREE,
            Math.atan2(centerVector[2], Math.hypot(centerVector[0], centerVector[1])) / RADIANS_PER_DEGREE,
        ],
        vector: centerVector,
        radius: radius + BOUNDING_MARGIN,
    };
}

export function createCanvasRenderer({
    geo,
    tree,
    regionColors,
    regionPalette,
    interactionRegions = null,
    waterColor = "#2f6fb3",
    loadWorldDetail = null,
    onWorldDetailReady = null,
    onWorldDetailError = null,
}) {
    let featuresDirty = true;
    let regionFeatures = [];
    let rootRegionFeatures = [];
    let interactionFeatures = [];
    let detailedRegionFeatures = null;
    let worldDetailFeatures = null;
    let worldDetailPromise = null;
    const pickFeatures = new Map();
    const unsubscribe = tree.onChange(() => {
        featuresDirty = true;
        pickFeatures.clear();
    });

    const featureForRing = (region, ring, points, fill, depth) => ({
        id: region.id,
        depth,
        fill,
        feature: {
            type: "Feature",
            properties: {id: region.id},
            geometry: geometryForD3(regionToGeometry(points, {...region, rings: [ring]})),
        },
        cap: ringCap(points, ring),
    });

    const refreshFeatures = () => {
        regionFeatures = [];
        rootRegionFeatures = [];
        interactionFeatures = [];
        detailedRegionFeatures = null;
        const interactionRegionIds = new Set(Object.keys(interactionRegions?.regions ?? {}));
        for (const region of tree.regions.values()) {
            if (region.id !== tree.rootId && interactionRegionIds.has(region.id)) continue;
            if (!region.rings.length) continue;
            const colorIndex = regionColors.get(region.id);
            const fill = regionPalette[colorIndex];
            if (typeof fill !== "string") throw new Error(`Missing color for geographic region: ${region.id}`);
            const target = region.id === tree.rootId
                ? rootRegionFeatures
                : interactionRegions ? interactionFeatures : regionFeatures;
            for (const ring of region.rings) target.push(featureForRing(region, ring, tree.points, fill, tree.depth(region.id)));
        }
        for (const [id, sourceRegion] of Object.entries(interactionRegions?.regions ?? {})) {
            if (!sourceRegion.rings.length) continue;
            const region = {...sourceRegion, id};
            const colorIndex = regionColors.get(id);
            const fill = regionPalette[colorIndex];
            if (typeof fill !== "string") throw new Error(`Missing color for geographic region: ${id}`);
            for (const ring of region.rings) {
                interactionFeatures.push(featureForRing(region, ring, interactionRegions.points, fill, tree.depth(id)));
            }
        }
        featuresDirty = false;
    };

    const refreshDetailedRegions = () => {
        detailedRegionFeatures = [];
        for (const region of tree.regions.values()) {
            if (region.id === tree.rootId || !region.rings.length) continue;
            const colorIndex = regionColors.get(region.id);
            const fill = regionPalette[colorIndex];
            if (typeof fill !== "string") throw new Error(`Missing color for geographic region: ${region.id}`);
            for (const ring of region.rings) {
                detailedRegionFeatures.push(featureForRing(region, ring, tree.points, fill, tree.depth(region.id)));
            }
        }
    };

    const requestWorldDetail = () => {
        if (!loadWorldDetail || worldDetailPromise) return;
        worldDetailPromise = Promise.resolve()
            .then(loadWorldDetail)
            .then(({points, regions}) => {
                const sourceRegion = regions[tree.rootId];
                if (!sourceRegion) throw new Error(`Missing detailed geometry for root region: ${tree.rootId}`);
                const region = {...sourceRegion, id: tree.rootId};
                const colorIndex = regionColors.get(region.id);
                const fill = regionPalette[colorIndex];
                if (typeof fill !== "string") throw new Error(`Missing color for geographic region: ${region.id}`);
                worldDetailFeatures = region.rings.map(ring => featureForRing(region, ring, points, fill, 0));
                onWorldDetailReady?.();
            })
            .catch(error => onWorldDetailError?.(error));
    };

    const draw = ({context, projection, center, zoom, selectedArea, traceFeature, traceStart, closeTarget, width, height, interactionActive = false}) => {
        if (featuresDirty) refreshFeatures();
        const useDetailedWorld = zoom >= 7 && !interactionActive;
        const useDetailedRegions = zoom >= 7 && !interactionActive;
        const useInteractionRegions = interactionActive || zoom < 7;
        if (useDetailedWorld && !worldDetailFeatures) requestWorldDetail();
        if (useDetailedRegions && detailedRegionFeatures === null) refreshDetailedRegions();
        const path = geo.geoPath(projection.projection, context);
        const visibleRegions = new Set(tree.visibleRegions(zoom).map(({id}) => id));
        const clipRadius = projection.clipAngle * RADIANS_PER_DEGREE;
        const centerVector = vectorFor(center);

        context.clearRect(0, 0, width, height);
        context.beginPath();
        path({type: "Sphere"});
        context.fillStyle = waterColor;
        context.fill();

        const rootFeatures = useDetailedWorld && worldDetailFeatures
            ? worldDetailFeatures
            : rootRegionFeatures;
        const visibleRootFeatures = [];
        for (const entry of rootFeatures) {
            if (!visibleRegions.has(entry.id)) continue;
            if (entry.cap && clipRadius + entry.cap.radius < Math.PI
                && centerVector[0] * entry.cap.vector[0]
                    + centerVector[1] * entry.cap.vector[1]
                    + centerVector[2] * entry.cap.vector[2] < Math.cos(clipRadius + entry.cap.radius)) continue;
            visibleRootFeatures.push(entry.feature);
        }
        if (visibleRootFeatures.length) {
            context.beginPath();
            path({type: "FeatureCollection", features: visibleRootFeatures});
            context.fillStyle = rootFeatures[0].fill;
            context.fill();
            context.lineWidth = 0.6;
            context.strokeStyle = "#9aa8b6";
            context.stroke();
        }

        const renderedRegions = useDetailedRegions
            ? detailedRegionFeatures
            : useInteractionRegions && interactionFeatures.length
                ? interactionFeatures
                : regionFeatures;
        for (const entry of renderedRegions) {
            if (entry.id === tree.rootId || !visibleRegions.has(entry.id)) continue;
            if (entry.cap && clipRadius + entry.cap.radius < Math.PI
                && centerVector[0] * entry.cap.vector[0]
                    + centerVector[1] * entry.cap.vector[1]
                    + centerVector[2] * entry.cap.vector[2] < Math.cos(clipRadius + entry.cap.radius)) continue;
            context.beginPath();
            path(entry.feature);
            context.fillStyle = entry.fill;
            context.fill();
            context.lineWidth = entry.depth === 0 ? 0.6 : 0.85;
            context.strokeStyle = entry.depth === 0 ? "#9aa8b6" : "#ffffff";
            context.stroke();
        }

        if (selectedArea) {
            context.beginPath();
            path({type: "Feature", properties: {}, geometry: geometryForD3(selectedArea)});
            context.fillStyle = "rgba(37, 99, 235, 0.24)";
            context.fill();
            context.lineWidth = 2;
            context.strokeStyle = "#2563eb";
            context.stroke();
        }

        if (traceFeature) {
            context.beginPath();
            path(traceFeature);
            context.lineWidth = 2.5;
            context.lineCap = "round";
            context.lineJoin = "round";
            context.strokeStyle = "#ef4444";
            context.stroke();
        }

        if (traceStart) {
            const point = projection.project(traceStart);
            if (point) {
                context.beginPath();
                context.arc(point[0], point[1], closeTarget ? 8 : 6, 0, Math.PI * 2);
                context.fillStyle = "#ffffff";
                context.fill();
                context.lineWidth = closeTarget ? 3 : 2;
                context.strokeStyle = closeTarget ? "#16a34a" : "#172033";
                context.stroke();
            }
        }
    };

    const pickRegion = (coordinate, zoom) => {
        const visibleRegions = tree.visibleRegions(zoom);
        for (let index = visibleRegions.length - 1; index > 0; index--) {
            const region = visibleRegions[index];
            const bounds = tree.bounds(region.id);
            if (!bounds || coordinate[0] < bounds[0][0] || coordinate[0] > bounds[1][0]
                || coordinate[1] < bounds[0][1] || coordinate[1] > bounds[1][1]) continue;
            let feature = pickFeatures.get(region.id);
            if (!feature) {
                feature = {
                    type: "Feature",
                    properties: {id: region.id},
                    geometry: geometryForD3(regionToGeometry(tree.points, region)),
                };
                pickFeatures.set(region.id, feature);
            }
            if (geo.geoContains(feature, coordinate)) return region.id;
        }
        return null;
    };

    const geometryForRegion = (regionId) => {
        const region = tree.get(regionId);
        return region ? regionToGeometry(tree.points, region) : null;
    };

    return {draw, refreshFeatures, pickRegion, geometryForRegion, destroy: unsubscribe};
}