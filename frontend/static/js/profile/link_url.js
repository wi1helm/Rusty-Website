import {translate} from "../shared/locale.js";

export function normalizeLinkUrl(value) {
    const raw = value.trim();

    if (!raw) {
        throw new Error(translate("profile.editor.linkUrlRequired", "Please enter a URL."));
    }

    let parsed;

    try {
        parsed = new URL(raw);
    } catch {
        throw new Error(translate("profile.editor.linkUrlInvalid", "Please enter a valid URL, including https://."));
    }

    if (parsed.protocol !== "https:") {
        throw new Error(translate("profile.editor.linkUrlHttps", "Only HTTPS links are supported."));
    }

    if (!parsed.hostname) {
        throw new Error(translate("profile.editor.linkWebsiteInvalid", "Please enter a valid website address."));
    }

    return parsed.href;
}