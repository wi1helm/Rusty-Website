import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import test from "node:test";
import {fileURLToPath} from "node:url";
import {runInNewContext} from "node:vm";
import {loadGeoRuntime} from "./geo_runtime.js";

test("local browser assets load the spherical D3 runtime without a remote script", async () => {
    const previousRuntime = globalThis.d3;
    delete globalThis.d3;
    const sandbox = {};
    const document = {
        head: {
            async append(script) {
                try {
                    const source = await readFile(fileURLToPath(script.src), "utf8");
                    runInNewContext(source, sandbox, {filename: script.src});
                    globalThis.d3 = sandbox.d3;
                    script.onload();
                } catch (error) {
                    script.onerror(error);
                }
            },
        },
        createElement: () => ({}),
    };

    try {
        const geo = await loadGeoRuntime(document);
        assert.equal(typeof geo.geoOrthographic, "function");
        assert.equal(typeof geo.geoPath, "function");
        assert.equal(typeof geo.geoContains, "function");
    } finally {
        if (previousRuntime === undefined) delete globalThis.d3;
        else globalThis.d3 = previousRuntime;
    }
});