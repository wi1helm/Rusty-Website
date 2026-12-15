import assert from "node:assert/strict";
import test from "node:test";
import {WheelZoomCooldown} from "./wheel_zoom.js";

test("wheel zoom remains blocked for the cooldown after page scrolling", () => {
    const cooldown = new WheelZoomCooldown({cooldownMs: 500});

    cooldown.recordPageScroll(1000);

    assert.equal(cooldown.canZoom(1499), false);
    assert.equal(cooldown.canZoom(1500), true);
});

test("a later page scroll starts a new cooldown", () => {
    const cooldown = new WheelZoomCooldown({cooldownMs: 500});

    cooldown.recordPageScroll(1000);
    cooldown.recordPageScroll(1400);

    assert.equal(cooldown.canZoom(1899), false);
    assert.equal(cooldown.canZoom(1900), true);
});