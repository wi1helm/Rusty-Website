let geoRuntimePromise = null;

function appendScript(document, source) {
    return new Promise((resolve, reject) => {
        const script = document.createElement("script");
        script.src = source;
        script.onload = resolve;
        script.onerror = () => reject(new Error(`Could not load geographic renderer asset: ${source}`));
        document.head.append(script);
    });
}

export function loadGeoRuntime(document = globalThis.document) {
    if (globalThis.d3?.geoOrthographic && globalThis.d3?.geoPath && globalThis.d3?.geoContains) {
        return Promise.resolve(globalThis.d3);
    }
    if (geoRuntimePromise) return geoRuntimePromise;
    if (!document?.head) return Promise.reject(new Error("Canvas globe requires a browser document"));

    geoRuntimePromise = (async () => {
        await appendScript(document, new URL("../vendor/d3-geo/d3-array.min.js", import.meta.url).href);
        await appendScript(document, new URL("../vendor/d3-geo/d3-geo.min.js", import.meta.url).href);
        const geo = globalThis.d3;
        if (!geo?.geoOrthographic || !geo?.geoPath || !geo?.geoContains) {
            throw new Error("Spherical projection functions are unavailable");
        }
        return geo;
    })().catch((error) => {
        geoRuntimePromise = null;
        throw error;
    });
    return geoRuntimePromise;
}