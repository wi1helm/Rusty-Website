export const MIN_GLOBE_ZOOM = 1.5;
export const MAX_GLOBE_ZOOM = 22;

export function copyGlobeView(view) {
    if (!view || typeof view !== "object" || Array.isArray(view)) return null;
    if (!Array.isArray(view.center) || view.center.length !== 2) return null;

    const [longitude, latitude] = view.center;
    if (!Number.isFinite(longitude) || !Number.isFinite(latitude) || !Number.isFinite(view.zoom)
        || longitude < -180 || longitude > 180 || latitude < -90 || latitude > 90
        || view.zoom < MIN_GLOBE_ZOOM || view.zoom > MAX_GLOBE_ZOOM) return null;

    return {center: [longitude, latitude], zoom: view.zoom};
}

export function captureGlobeView(map) {
    const center = map.getCenter();
    const longitude = ((center.lng + 180) % 360 + 360) % 360 - 180;
    return copyGlobeView({center: [longitude, center.lat], zoom: map.getZoom()});
}