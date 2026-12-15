import {locationToFeature} from "../globe/drawing_geometry.js";
import { copyGlobeView } from "../globe/view_state.js";
import {translate} from "../shared/locale.js";

export const POSITION_STATUSES = [
    "open",
    "closed",
    "archived",
    "filled"
];

const MAX_STATUS_INFORMATION_SIZE = 512 * 1024;
const MAX_LOCATION_VERTICES = 20_000;
const encoder = new TextEncoder();

function copyLocation(location) {
    if (!location) return null;
    if (!Array.isArray(location.coordinates)) return location;
    return {
        ...location,
        coordinates: copyNestedArray(location.coordinates),
    };
}

function copyNestedArray(value) {
    return Array.isArray(value) ? value.map(copyNestedArray) : value;
}

function serializedSize(value) {
    return encoder.encode(JSON.stringify(value)).length;
}

function locationVertexCount(location) {
    if (location?.type === "Polygon") return location.coordinates.reduce((count, ring) => count + Math.max(0, ring.length - 1), 0);
    if (location?.type === "MultiPolygon") {
        return location.coordinates.reduce((count, polygon) => count
            + polygon.reduce((polygonCount, ring) => polygonCount + Math.max(0, ring.length - 1), 0), 0);
    }
    return Infinity;
}

function validatedLocation(location) {
    const feature = locationToFeature(location);
    if (!feature) {
        throw new RangeError(translate("profile.editor.locationInvalid", "The position location is invalid. Draw a new closed area before saving."));
    }
    if (locationVertexCount(location) > MAX_LOCATION_VERTICES) {
        throw new RangeError(translate("profile.editor.locationTooDetailed", "This location contains more than 20,000 geographic vertices."));
    }
    return copyLocation(location);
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
            draft.location = copyLocation(record.information.location);
        }
        if (status === "open" && record.information && typeof record.information === "object"
            && Object.prototype.hasOwnProperty.call(record.information, "locationView")) {
            draft.locationView = copyGlobeView(record.information.locationView) ?? record.information.locationView;
        }
        drafts[status] = draft;
    }

    return drafts;
}

export function saveInformationDraft(drafts, status, information, location = undefined, locationView = undefined) {
    if (!POSITION_STATUSES.includes(status)) return;

    const draft = {information};
    if (status === "open") {
        const previousHasLocation = Object.prototype.hasOwnProperty.call(drafts.open ?? {}, "location");
        const selectedLocation = location === undefined && previousHasLocation ? drafts.open.location : location;
        if (selectedLocation !== undefined && selectedLocation !== null) {
            draft.location = copyLocation(selectedLocation);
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
        throw new RangeError(translate("profile.editor.statusTooLarge", "Status information, including its location and map view, must be 512 KiB or less. Shorten the information."));
    }
    if (status === "open" && Object.prototype.hasOwnProperty.call(draft ?? {}, "location")) {
        information.location = validatedLocation(draft.location);
    }
    if (status === "open" && Object.prototype.hasOwnProperty.call(draft ?? {}, "locationView")) {
        const view = copyGlobeView(draft.locationView);
        if (!information.location || !view) {
            throw new RangeError(translate("profile.editor.locationViewInvalid", "The position location view is invalid."));
        }
        information.locationView = view;
    }
    if (serializedSize(information) > MAX_STATUS_INFORMATION_SIZE) {
        throw new RangeError(translate("profile.editor.statusTooLargeLocation", "Status information, including its location and map view, must be 512 KiB or less. Shorten the information."));
    }
    return information;
}