import assert from "node:assert/strict";
import {readdir, readFile} from "node:fs/promises";
import {join, relative} from "node:path";
import {fileURLToPath} from "node:url";
import test from "node:test";
import {translate} from "./locale.js";

const projectRoot = fileURLToPath(new URL("../../../../", import.meta.url));

async function sourceFiles(directory, extension) {
    const files = [];
    for (const entry of await readdir(directory, {withFileTypes: true})) {
        const path = join(directory, entry.name);
        if (entry.isDirectory()) {
            if (entry.name !== "vendor") files.push(...await sourceFiles(path, extension));
        } else if (entry.name.endsWith(extension) && !entry.name.endsWith(".test.js")) {
            files.push(path);
        }
    }
    return files;
}

test("English and Swedish catalogs have matching, non-empty messages", async () => {
    const catalogs = JSON.parse(await readFile(join(projectRoot, "frontend/locales/interface.json"), "utf8"));
    const english = Object.keys(catalogs.en).sort();
    const swedish = Object.keys(catalogs.sv).sort();

    assert.deepEqual(swedish, english);
    for (const locale of ["en", "sv"]) {
        for (const [key, value] of Object.entries(catalogs[locale])) {
            assert.equal(typeof value, "string", `${locale}.${key} must be a string`);
            assert.ok(value.trim(), `${locale}.${key} must not be empty`);
        }
    }
});

test("template and browser translation references exist in both catalogs", async () => {
    const catalogs = JSON.parse(await readFile(join(projectRoot, "frontend/locales/interface.json"), "utf8"));
    const files = [
        ...await sourceFiles(join(projectRoot, "frontend/templates"), ".html"),
        ...await sourceFiles(join(projectRoot, "frontend/static/js"), ".js"),
        ...await sourceFiles(join(projectRoot, "src"), ".rs")
    ];
    const missing = [];

    for (const path of files) {
        const source = await readFile(path, "utf8");
        const patterns = [
            /locale\.text\(["']([^"']+)["']/g,
            /(?:translate|showStatus)\(\s*["']([^"']+)["']/g,
            /["']((?:language|common|login|join|registration|organization|error|home|workspace|settings|dashboard|profile|globe|members|client|api|validation)\.[A-Za-z0-9.]+)["']/g
        ];
        for (const pattern of patterns) {
            for (const [, key] of source.matchAll(pattern)) {
                for (const locale of ["en", "sv"]) {
                    if (!(key in catalogs[locale])) missing.push(`${relative(projectRoot, path)}: ${locale}.${key}`);
                }
            }
        }
    }

    assert.deepEqual(missing, []);
});

test("translate interpolates values and falls back for missing keys", () => {
    const previousDocument = globalThis.document;
    globalThis.document = {body: {dataset: {messages: JSON.stringify({greeting: "Hej {name}"})}}};

    try {
        assert.equal(translate("greeting", "Hello {name}", {name: "Anna"}), "Hej Anna");
        assert.equal(translate("unknown.key", "Fallback text"), "Fallback text");
    } finally {
        if (previousDocument === undefined) delete globalThis.document;
        else globalThis.document = previousDocument;
    }
});