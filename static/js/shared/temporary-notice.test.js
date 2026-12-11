import assert from "node:assert/strict";
import test from "node:test";
import { showTemporaryNotice } from "./temporary-notice.js";

test("temporary notices clear their URL token and remove themselves after the dismissal delay", () => {
    const timers = [];
    const replacedStates = [];
    const historyState = { retained: true };
    const browserWindow = {
        location: { href: "https://example.test/members?notice=role-updated&filter=pending#list" },
        history: {
            state: historyState,
            replaceState: (...args) => replacedStates.push(args)
        },
        setTimeout: (callback, delay) => timers.push({ callback, delay })
    };
    const noticeClasses = [];
    let removed = false;
    const notice = {
        classList: { add: (className) => noticeClasses.push(className) },
        remove: () => { removed = true; }
    };

    showTemporaryNotice(notice, browserWindow);

    assert.equal(replacedStates.length, 1);
    assert.equal(replacedStates[0][0], historyState);
    assert.equal(replacedStates[0][2], "https://example.test/members?filter=pending#list");
    assert.equal(timers[0].delay, 5000);
    assert.equal(removed, false);

    timers.shift().callback();
    assert.deepEqual(noticeClasses, ["is-dismissing"]);
    assert.equal(timers[0].delay, 250);
    assert.equal(removed, false);

    timers.shift().callback();
    assert.equal(removed, true);
});

test("temporary notices without a notice query still dismiss", () => {
    const timers = [];
    const replacedStates = [];
    const browserWindow = {
        location: { href: "https://example.test/members" },
        history: { state: null, replaceState: (...args) => replacedStates.push(args) },
        setTimeout: (callback, delay) => timers.push({ callback, delay })
    };
    const notice = { classList: { add() {} }, remove() {} };

    showTemporaryNotice(notice, browserWindow);

    assert.equal(replacedStates.length, 0);
    assert.equal(timers[0].delay, 5000);
});