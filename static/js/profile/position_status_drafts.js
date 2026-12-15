import { polygonToFeature, traceToPolygon } from "../globe/drawing_geometry.js";
import { copyGlobeView } from "../globe/view_state.js";

export const POSITION_STATUSES = [
    "open",
    "closed",
    "archived",
    "filled"
];

const MAX_STATUS_INFORMATION_SIZE = 10_000;
const MAX_LOCATION_VERTICES = 256;
const TARGET_STATUS_INFORMATION_SIZE = 9_900;
const encoder = new TextEncoder();

function copyPolygon(location) {
    if (!location) return null;
    if (!Array.isArray(location.coordinates)) return location;
    return {
        ...location,
        coordinates: location.coordinates.map(ring => Array.isArray(ring)
            ? ring.map(coordinate => Array.isArray(coordinate) ? [...coordinate] : coordinate)
            : ring)
    };
}

function serializedSize(value) {
    return encoder.encode(JSON.stringify(value)).length;
}

function simplifyPath(points, tolerance) {
    if (points.length <= 2) return points;

    const keep = new Uint8Array(points.length);
    keep[0] = 1;
    keep[points.length - 1] = 1;
    const pending = [[0, points.length - 1]];
    const toleranceSquared = tolerance * tolerance;

    while (pending.length) {
        const [start, end] = pending.pop();
        let farthestIndex = -1;
        let farthestDistance = toleranceSquared;
        const a = points[start];
        const b = points[end];
        const dx = b[0] - a[0];
        const dy = b[1] - a[1];
        const lengthSquared = dx * dx + dy * dy;

        for (let index = start + 1; index < end; index++) {
            const point = points[index];
            const projection = lengthSquared === 0
                ? 0
                : Math.max(0, Math.min(1, ((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / lengthSquared));
            const nearest = [a[0] + projection * dx, a[1] + projection * dy];
            const distance = (point[0] - nearest[0]) ** 2 + (point[1] - nearest[1]) ** 2;
            if (distance > farthestDistance) {
                farthestDistance = distance;
                farthestIndex = index;
            }
        }

        if (farthestIndex !== -1) {
            keep[farthestIndex] = 1;
            pending.push([start, farthestIndex], [farthestIndex, end]);
        }
    }

    return points.filter((_, index) => keep[index]);
}

function simplifyRing(vertices, tolerance) {
    let splitIndex = 1;
    let farthestDistance = 0;
    const anchor = vertices[0];
    for (let index = 1; index < vertices.length; index++) {
        const dx = vertices[index][0] - anchor[0];
        const dy = vertices[index][1] - anchor[1];
        const distance = dx * dx + dy * dy;
        if (distance > farthestDistance) {
            farthestDistance = distance;
            splitIndex = index;
        }
    }

    const firstPath = simplifyPath(vertices.slice(0, splitIndex + 1), tolerance);
    const secondPath = simplifyPath([...vertices.slice(splitIndex), anchor], tolerance);
    return [...firstPath, ...secondPath.slice(1, -1)];
}

function compactLocation(information, location) {
    const feature = polygonToFeature(location);
    if (!feature) {
        throw new RangeError("The position location is invalid. Draw a new closed area before saving.");
    }

    const vertices = feature.geometry.coordinates[0].slice(0, -1);
    const fits = geometry => geometry.coordinates[0].length <= MAX_LOCATION_VERTICES + 1
        && serializedSize({...information, location: geometry}) <= TARGET_STATUS_INFORMATION_SIZE;
    for (let precision = 7; precision >= 4; precision--) {
        const scale = 10 ** precision;
        const rounded = vertices.map(([longitude, latitude]) => [
            Math.round(longitude * scale) / scale,
            Math.round(latitude * scale) / scale
        ]);
        const candidate = traceToPolygon(rounded)?.geometry;
        if (candidate && fits(candidate)) {
            return candidate;
        }
    }

    let tolerance = 1e-7;
    while (tolerance <= 180) {
        const candidate = traceToPolygon(simplifyRing(vertices, tolerance))?.geometry;
        if (candidate && fits(candidate)) {
            return candidate;
        }
        tolerance *= 2;
    }

    throw new RangeError("This location is too detailed to save. Draw a simpler area or shorten the open-position information.");
}

function informationText(information) {
    const text = information && typeof information === "object"
        ? information.information
        : information;
    return typeof text === "string" ? text : "";
}

export function createStatusDrafts(statusRecords = []) {
    const drafts = {};

    for (const status of POSITION_STATUSES) {
        const record = statusRecords.find(item => item.status === status);
        if (!record) continue;

        const draft = {information: informationText(record.information)};
        if (status === "open" && record.information && typeof record.information === "object"
            && Object.prototype.hasOwnProperty.call(record.information, "location")) {
            draft.location = copyPolygon(record.information.location);
        }
        if (status === "open" && record.information && typeof record.information === "object"
            && Object.prototype.hasOwnProperty.call(record.information, "locationView")) {
            draft.locationView = copyGlobeView(record.information.locationView) ?? record.information.locationView;
        }
        drafts[status] = draft;
    }

    return drafts;
}

export function saveInformationDraft(drafts, status, information, location = null, locationView = undefined) {
    if (!POSITION_STATUSES.includes(status)) return;

    const draft = {information};
    if (status === "open") {
        const previousHasLocation = Object.prototype.hasOwnProperty.call(drafts.open ?? {}, "location");
        const selectedLocation = location ?? (previousHasLocation ? drafts.open.location : undefined);
        if (location !== null || previousHasLocation) {
            draft.location = copyPolygon(selectedLocation);
        }
        const previousHasView = Object.prototype.hasOwnProperty.call(drafts.open ?? {}, "locationView");
        const selectedView = locationView ?? (previousHasView ? drafts.open.locationView : undefined);
        if (selectedView !== undefined && selectedLocation) {
            draft.locationView = copyGlobeView(selectedView) ?? selectedView;
        }
    }
    drafts[status] = draft;
}

export function statusInformationForSave(status, draft) {
    const information = {information: typeof draft?.information === "string" ? draft.information : ""};
    if (serializedSize(information) > MAX_STATUS_INFORMATION_SIZE) {
        throw new RangeError("Status information, including its location and map view, must be 10,000 bytes or less. Shorten the information.");
    }
    if (status === "open" && Object.prototype.hasOwnProperty.call(draft ?? {}, "location")) {
        if (draft.location?.type !== "Polygon") {
            throw new RangeError("The position location is invalid. Draw a new closed area before saving.");
        }
        information.location = compactLocation(information, draft.location);
    }
    if (status === "open" && Object.prototype.hasOwnProperty.call(draft ?? {}, "locationView")) {
        const view = copyGlobeView(draft.locationView);
        if (!information.location || !view) {
            throw new RangeError("The position location view is invalid.");
        }
        information.locationView = view;
    }
    if (serializedSize(information) > MAX_STATUS_INFORMATION_SIZE) {
        throw new RangeError("Status information, including its location and map view, must be 10,000 bytes or less. Shorten the information or draw a simpler area.");
    }
    return information;
}