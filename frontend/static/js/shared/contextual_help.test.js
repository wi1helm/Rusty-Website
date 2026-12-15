import assert from "node:assert/strict";
import test from "node:test";
import {bindContextualHelp} from "./contextual_help.js";

function createEventTarget() {
    const listeners = new Map();
    const attributes = new Map();

    return {
        attributes,
        focused: false,
        addEventListener(type, listener) {
            listeners.set(type, listener);
        },
        contains(target) {
            return target === this;
        },
        dispatch(type, event = {}) {
            listeners.get(type)?.({target: this, ...event});
        },
        focus() {
            this.focused = true;
        },
        setAttribute(name, value) {
            attributes.set(name, value);
        }
    };
}

test("contextual help toggles and closes when the user clicks elsewhere", () => {
    const trigger = createEventTarget();
    const message = {hidden: true};
    const ownerDocument = createEventTarget();

    bindContextualHelp(trigger, message, ownerDocument);
    trigger.dispatch("click", {stopPropagation() {}});

    assert.equal(message.hidden, false);
    assert.equal(trigger.attributes.get("aria-expanded"), "true");

    ownerDocument.dispatch("click", {target: {}});

    assert.equal(message.hidden, true);
    assert.equal(trigger.attributes.get("aria-expanded"), "false");
});

test("Escape closes contextual help and returns focus to its trigger", () => {
    const trigger = createEventTarget();
    const message = {hidden: false};
    const ownerDocument = createEventTarget();
    let defaultPrevented = false;

    bindContextualHelp(trigger, message, ownerDocument);
    ownerDocument.dispatch("keydown", {
        key: "Escape",
        preventDefault() {
            defaultPrevented = true;
        }
    });

    assert.equal(message.hidden, true);
    assert.equal(trigger.attributes.get("aria-expanded"), "false");
    assert.equal(trigger.focused, true);
    assert.equal(defaultPrevented, true);
});