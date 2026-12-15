import assert from "node:assert/strict";
import test from "node:test";
import {
    createStatusDrafts,
    saveInformationDraft,
    statusInformationForSave
} from "./position_status_drafts.js";
import { polygonToFeature } from "../globe/drawing_geometry.js";
import {regionToGeometry} from "../globe/region_geometry.js";
import {points as landscapePoints} from "../globe/landscape_points.js";
import {regions as landscapeRegions} from "../globe/landscape_regions.js";

const location = {
    type: "Polygon",
    coordinates: [[[10, 10], [14, 10], [12, 13], [10, 10]]]
};

test("open location drafts survive status switches and serialize beside the information text", () => {
    const drafts = createStatusDrafts([
        {status: "open", information: {information: "Current opening", location}},
        {status: "closed", information: {information: "Closed note"}}
    ]);
    const replacement = {
        type: "Polygon",
        coordinates: [[[20, 20], [24, 20], [22, 23], [20, 20]]]
    };

    saveInformationDraft(drafts, "open", "Updated opening", replacement);
    saveInformationDraft(drafts, "closed", "Updated closed note", replacement);

    assert.deepEqual(statusInformationForSave("open", drafts.open), {
        information: "Updated opening",
        location: replacement
    });
    assert.deepEqual(statusInformationForSave("closed", drafts.closed), {
        information: "Updated closed note"
    });
    assert.deepEqual(statusInformationForSave("open", drafts.open).location, replacement);
});

test("legacy open status information loads without inventing a location", () => {
    const drafts = createStatusDrafts([
        {status: "open", information: {information: "Legacy details"}}
    ]);

    assert.deepEqual(drafts.open, {information: "Legacy details"});
    assert.deepEqual(statusInformationForSave("open", drafts.open), {
        information: "Legacy details"
    });
});

test("position globe view is loaded and saved beside its open location only", () => {
    const view = {center: [18.06, 59.33], zoom: 5.25};
    const replacementView = {center: [10.75, 58.97], zoom: 6.5};
    const drafts = createStatusDrafts([
        {status: "open", information: {information: "Current opening", location, locationView: view}},
        {status: "closed", information: {information: "Closed note"}}
    ]);

    assert.deepEqual(drafts.open.locationView, view);
    saveInformationDraft(drafts, "open", "Updated opening", location, replacementView);
    saveInformationDraft(drafts, "closed", "Updated closed note", location, replacementView);

    assert.deepEqual(statusInformationForSave("open", drafts.open), {
        information: "Updated opening",
        location,
        locationView: replacementView
    });
    assert.deepEqual(statusInformationForSave("closed", drafts.closed), {
        information: "Updated closed note"
    });
});

test("invalid saved position views are rejected instead of being silently persisted", () => {
    const drafts = createStatusDrafts([
        {status: "open", information: {information: "Current opening", location, locationView: {center: [181, 91], zoom: 99}}}
    ]);

    assert.throws(() => statusInformationForSave("open", drafts.open), /view is invalid/);
});

test("invalid saved location data is not silently discarded", () => {
    for (const invalidLocation of [{type: "Point"}, null]) {
        const drafts = createStatusDrafts([
            {status: "open", information: {information: "Legacy details", location: invalidLocation}}
        ]);

        assert.throws(() => statusInformationForSave("open", drafts.open), /location is invalid/);
    }
});

test("open location geometry retains every source vertex without rounding or simplification", () => {
    const ring = [];
    for (let index = 0; index < 800; index++) {
        const angle = index * Math.PI * 2 / 800;
        ring.push([20 + Math.cos(angle), 30 + Math.sin(angle)]);
    }
    ring.push(ring[0]);

    const information = statusInformationForSave("open", {
        information: "A position",
        location: {type: "Polygon", coordinates: [ring]}
    });

    assert.ok(new TextEncoder().encode(JSON.stringify(information)).length > 10_000);
    assert.ok(polygonToFeature(information.location));
    assert.deepEqual(information.location.coordinates[0], ring);
});

test("selected Swedish landscape is saved as its exact bounded MultiPolygon", () => {
    const region = landscapeRegions["landskap-105"];
    const location = regionToGeometry(landscapePoints, region);
    const information = statusInformationForSave("open", {information: "A position", location});

    assert.equal(information.location.type, "MultiPolygon");
    assert.equal(information.location.coordinates.length, region.rings.length);
    assert.deepEqual(information.location, location);
    assert.ok(new TextEncoder().encode(JSON.stringify(information)).length <= 512 * 1024);
});

test("oversized information is rejected without dropping its location", () => {
    assert.throws(() => statusInformationForSave("open", {
        information: "x".repeat(512 * 1024),
        location
    }), /512 KiB or less/);
});