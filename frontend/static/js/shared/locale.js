function messages() {
    if (typeof document === "undefined") return {};

    try {
        return JSON.parse(document.body?.dataset?.messages ?? "{}");
    } catch {
        return {};
    }
}

export function translate(key, fallback = key, values = {}) {
    const template = messages()[key] ?? fallback;
    if (typeof template !== "string") return fallback;

    return template.replace(/\{(\w+)\}/g, (placeholder, name) => {
        const value = values[name];
        return value === undefined || value === null ? placeholder : String(value);
    });
}