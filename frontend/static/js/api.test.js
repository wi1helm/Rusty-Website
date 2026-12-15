import assert from "node:assert/strict";
import test from "node:test";
import {postJson, postMultipart} from "./api.js";

test("postJson returns data from the shared success envelope", async () => {
    globalThis.fetch = async () => new Response(JSON.stringify({ok: true, data: {redirectTo: "/dashboard"}}), {
        status: 201,
        headers: { "content-type": "application/json" }
    });

    const result = await postJson("/api/organizations/registration", {});

    assert.deepEqual(result, {ok: true, data: {redirectTo: "/dashboard"}});
});

test("postJson returns structured errors and field reasons", async () => {
    globalThis.fetch = async () => new Response(JSON.stringify({
        ok: false,
        error: {
            code: "VALIDATION",
            message: "Check the submitted information.",
            fields: {email: "Please enter a valid email address."}
        }
    }), {
        status: 400,
        headers: { "content-type": "application/json" }
    });

    assert.deepEqual(await postJson("/api/organizations/registration", {}), {
        ok: false,
        error: {
            code: "VALIDATION",
            message: "Check the submitted information.",
            fields: {email: "Please enter a valid email address."}
        }
    });
});

test("postJson localizes keyed API and field errors while preserving error codes", async () => {
    const previousDocument = globalThis.document;
    globalThis.document = {
        body: {
            dataset: {
                messages: JSON.stringify({
                    "validation.login.credentials": "Ange en giltig e-postadress och ett lösenord.",
                    "validation.email": "Ange en giltig e-postadress.",
                    "validation.password": "Ange ett giltigt lösenord."
                })
            }
        }
    };
    globalThis.fetch = async () => new Response(JSON.stringify({
        ok: false,
        error: {
            code: "VALIDATION",
            message: "Enter a valid email address and password.",
            messageKey: "validation.login.credentials",
            fields: {email: "Enter a valid email address.", password: "Enter a valid password."},
            fieldKeys: {email: "validation.email", password: "validation.password"}
        }
    }), {
        status: 400,
        headers: {"content-type": "application/json"}
    });

    try {
        assert.deepEqual(await postJson("/api/auth/login", {}), {
            ok: false,
            error: {
                code: "VALIDATION",
                message: "Ange en giltig e-postadress och ett lösenord.",
                fields: {email: "Ange en giltig e-postadress.", password: "Ange ett giltigt lösenord."}
            }
        });
    } finally {
        if (previousDocument === undefined) delete globalThis.document;
        else globalThis.document = previousDocument;
    }
});

test("postJson maps network failures to a result instead of throwing", async () => {
    globalThis.fetch = async () => {
        throw new Error("offline");
    };

    assert.deepEqual(await postJson("/api/auth/login", {}), {
        ok: false,
        error: {
            code: "NETWORK",
            message: "Unable to reach the server. Check your connection and try again."
        }
    });
});

test("postJson sends credentials and a JSON request body", async () => {
    let request;
    globalThis.fetch = async (url, options) => {
        request = { url, ...options };
        return new Response(JSON.stringify({ok: true, data: {}}), {
            status: 200,
            headers: { "content-type": "application/json" }
        });
    };

    await postJson("/api/auth/login", {email: "member@example.com", password: "secret"});

    assert.equal(request.url, "/api/auth/login");
    assert.equal(request.method, "POST");
    assert.equal(request.headers["Content-Type"], "application/json");
    assert.deepEqual(JSON.parse(request.body), {email: "member@example.com", password: "secret"});
    assert.equal(request.credentials, "same-origin");
});

test("postMultipart leaves the content type to the browser", async () => {
    let request;
    globalThis.fetch = async (url, options) => {
        request = {url, ...options};
        return new Response(JSON.stringify({ok: true, data: {}}), {
            status: 200,
            headers: {"content-type": "application/json"}
        });
    };

    const formData = new FormData();
    formData.append("image_type", "logo");
    await postMultipart("/api/profile/image", formData);

    assert.equal(request.method, "POST");
    assert.equal(request.headers["Content-Type"], undefined);
    assert.equal(request.body, formData);
});