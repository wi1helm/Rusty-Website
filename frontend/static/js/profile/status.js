/* =========================================================
   profile/status.js  (EDITOR only)
========================================================= */

import { $ } from "../shared/helpers.js";
import {translate} from "../shared/locale.js";

let statusTimeout = null;

export function showStatus(messageKey, fallback = messageKey) {
    const statusElement = $("#profile-editor-status");

    if (!statusElement) {
        return;
    }
    statusElement.textContent = translate(messageKey, fallback);

    clearTimeout(statusTimeout);

    statusTimeout = setTimeout(() => {
        statusElement.textContent = "";
    }, 6000);
}