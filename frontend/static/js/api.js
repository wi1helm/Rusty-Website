import {translate} from "./shared/locale.js";

function errorResult(code, message, fields, messageKey, fieldKeys) {
    const error = {code, message: messageKey ? translate(messageKey, message) : message};
    if (fields && typeof fields === "object" && !Array.isArray(fields)) {
        error.fields = Object.fromEntries(Object.entries(fields).map(([field, reason]) => [
            field,
            fieldKeys?.[field] ? translate(fieldKeys[field], reason) : reason
        ]));
    }
    return {ok: false, error};
}

async function sendRequest(url, options) {
    let response;

    try {
        response = await fetch(url, {
            credentials: "same-origin",
            ...options,
            headers: {
                Accept: "application/json",
                ...options.headers
            }
        });
    } catch {
        return errorResult("NETWORK", "Unable to reach the server. Check your connection and try again.", undefined, "client.error.network");
    }

    let envelope;
    try {
        envelope = await response.json();
    } catch {
        return errorResult("SERVER", "The server returned an invalid response. Please try again.", undefined, "client.error.invalidResponse");
    }

    if (!response.ok || envelope?.ok !== true) {
        return errorResult(
            envelope?.error?.code || "SERVER",
            envelope?.error?.message || "Something went wrong. Please try again.",
            envelope?.error?.fields,
            envelope?.error?.messageKey,
            envelope?.error?.fieldKeys
        );
    }

    return {ok: true, data: envelope.data ?? {}};
}

export async function postJson(url, body = {}) {
    let serializedBody;
    try {
        serializedBody = JSON.stringify(body);
    } catch {
        return errorResult("VALIDATION", "The submitted information could not be processed.", undefined, "client.error.requestSerialization");
    }

    return sendRequest(url, {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: serializedBody
    });
}

export function postMultipart(url, formData) {
    return sendRequest(url, {
        method: "POST",
        headers: {},
        body: formData
    });
}