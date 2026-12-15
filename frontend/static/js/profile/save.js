/* =========================================================
   profile/save.js  (EDITOR only)
========================================================= */

import { $ } from "../shared/helpers.js";
import { getCurrentStatus } from "../shared/graph/graph.js";
import {postJson} from "../api.js";
import { showStatus } from "./status.js";
import {translate} from "../shared/locale.js";

function savePayload(state) {
    return {
        display_name: state.displayName,
        about: state.about,
        links: state.links.map(({label, url}) => ({label, url})),
        positions: state.graph.positions.map((position) => ({
            id: position.id,
            client_id: position.client_id,
            title: position.title,
            description: position.description,
            current_status: getCurrentStatus(position)?.status,
            statuses: position.statuses.map(({status, information}) => ({status, information}))
        })),
        connections: state.graph.connections.map(({from, to}) => ({from, to}))
    };
}

function clearSaveErrors() {
    document.querySelectorAll("[data-profile-save-error]").forEach((message) => {
        message.textContent = "";
        message.hidden = true;
    });
    document.querySelectorAll("#display-name-input[aria-invalid], #about-input[aria-invalid]")
        .forEach((input) => input.removeAttribute("aria-invalid"));
}

function showSaveError(error) {
    let hasFieldMessage = false;
    const feedback = [...document.querySelectorAll("[data-profile-save-error]")];
    const inputs = {
        display_name: $("#display-name-input"),
        about: $("#about-input")
    };

    for (const [field, reason] of Object.entries(error.fields ?? {})) {
        const message = feedback.find((element) => element.dataset.profileSaveError === field);
        if (!message) continue;

        message.textContent = reason;
        message.hidden = false;
        inputs[field]?.setAttribute("aria-invalid", "true");
        message.closest("dialog")?.showModal();
        hasFieldMessage = true;
    }

    if (!hasFieldMessage) showStatus(error.message);
}


export function initSave(state) {
    const saveButton = $("#save-profile");

    if (!saveButton) return;

    saveButton.addEventListener("click", async () => {
        const originalText = saveButton.textContent;

        saveButton.disabled = true;
        saveButton.textContent = translate("profile.editor.saving", "Saving…");

        try {
            clearSaveErrors();
            const result = await postJson("/api/profile/update", savePayload(state));
            if (!result.ok) {
                showSaveError(result.error);
                return;
            }

            showStatus("profile.editor.profileSaved", "Profile and organization graph saved.");
        } catch {
            showStatus("profile.editor.profileSaveError", "Could not save your profile. Please try again.");

        } finally {
            saveButton.disabled = false;
            saveButton.textContent = originalText;
        }
    });
}