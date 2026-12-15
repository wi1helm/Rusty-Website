import { openDialog, closeDialog } from "./dialogs.js";

import {
    createPosition,
    getCurrentStatus
} from "../shared/graph/graph.js";

import { renderGraph } from "../shared/graph/graph_renderer.js";
import { createClientId } from "../shared/helpers.js";
import { bindContextualHelp } from "../shared/contextual_help.js";
import { mountGlobe } from "../globe/index.js";
import {translate} from "../shared/locale.js";
import {
    createStatusDrafts,
    POSITION_STATUSES,
    saveInformationDraft,
    statusInformationForSave
} from "./position_status_drafts.js";


/*
 * Initialization
 */

export function initGraph(state) {
    const elements = {
        positionsContainer: document.querySelector(
            ".organization-graph-positions"
        ),
        placeholder: document.querySelector(
            "#organization-graph-placeholder"
        ),
        addButton: document.querySelector(
            "#add-position-button"
        ),
        connectButton: document.querySelector(
            "#connect-position-button"
        ),
        dialog: document.querySelector(
            "#position-dialog"
        ),
        dialogTitle: document.querySelector(
            "#position-dialog-title"
        ),
        form: document.querySelector(
            "#position-form"
        ),
        formError: document.querySelector(
            "#position-form-error"
        ),
        locationPanel: document.querySelector(
            "#position-location-panel"
        ),
        locationMap: document.querySelector(
            "#position-location-map"
        ),
        locationStatus: document.querySelector(
            "#position-location-status"
        ),
        locationHelpTrigger: document.querySelector(
            "#position-location-help-trigger"
        ),
        locationHelpMessage: document.querySelector(
            "#position-location-guidance"
        )
    };

    elements.statusSelect =
        elements.form?.elements.namedItem("status");

    if (
        !elements.positionsContainer ||
        !elements.placeholder ||
        !elements.addButton ||
        !elements.connectButton ||
        !elements.dialog ||
        !elements.dialogTitle ||
        !elements.form ||
        !elements.formError ||
        !elements.locationPanel ||
        !elements.locationMap ||
        !elements.locationStatus ||
        !elements.locationHelpTrigger ||
        !elements.locationHelpMessage ||
        !elements.statusSelect
    ) {
        console.warn("Could not initialize organization graph.");
        return;
    }

    const editor = {
        state,
        elements,

        editingPosition: null,
        statusDrafts: {},
        dirtyStatusDrafts: new Set(),
        locationArea: null,
        locationView: null,
        locationGlobe: null,
        locationGlobePromise: null,
        locationMountGeneration: 0,

        connecting: false,
        connectionSource: null
    };

    renderEditorGraph(editor);

    bindAddPosition(editor);
    bindConnectionMode(editor);
    bindPositionSelection(editor);
    bindStatusSelection(editor);
    bindPositionForm(editor);
    bindLocationGlobe(editor);
}


/*
 * Rendering
 */

function renderEditorGraph(editor) {
    const { state, elements } = editor;

    renderGraph(
        state.graph,
        elements.positionsContainer
    );

    elements.placeholder.hidden =
        state.graph.positions.length > 0;

    // Restore selected position after rendering.
    if (editor.connectionSource) {
        const card = findPositionCard(
            editor,
            editor.connectionSource.client_id
        );

        card?.classList.add("is-connection-source");
    }

    updateConnectionModeUI(editor);
}


/*
 * Add position
 */

function bindAddPosition(editor) {
    const { elements } = editor;

    elements.addButton.addEventListener("click", () => {
        cancelConnectionMode(editor);

        editor.editingPosition = null;
        editor.statusDrafts = {};
        editor.dirtyStatusDrafts = new Set();
        editor.locationArea = null;
        editor.locationView = null;

        openNewPositionDialog(
            elements.form,
            elements.dialog,
            elements.dialogTitle,
            elements.statusSelect
        );
        editor.showLocationGlobe();
    });
}


/*
 * Connection mode
 */

function bindConnectionMode(editor) {
    const { connectButton } = editor.elements;

    connectButton.addEventListener("click", () => {
        if (editor.connecting) {
            cancelConnectionMode(editor);
            return;
        }

        editor.connecting = true;
        editor.connectionSource = null;

        updateConnectionModeUI(editor);
    });

    document.addEventListener("keydown", event => {
        if (
            event.key === "Escape" &&
            editor.connecting
        ) {
            cancelConnectionMode(editor);
        }
    });
}


function handleConnectionSelection(editor, position) {
    // First click: select the manager.
    if (!editor.connectionSource) {
        editor.connectionSource = position;

        findPositionCard(
            editor,
            position.client_id
        )?.classList.add("is-connection-source");

        updateConnectionModeUI(editor);
        return;
    }

    const source = editor.connectionSource;
    const target = position;

    // Clicking the same position deselects it.
    if (source.client_id === target.client_id) {
        editor.connectionSource = null;

        findPositionCard(
            editor,
            source.client_id
        )?.classList.remove("is-connection-source");

        updateConnectionModeUI(editor);
        return;
    }

    toggleConnection(editor, source, target);
}


function toggleConnection(editor, source, target) {
    const { graph } = editor.state;

    const existingConnection = graph.connections.find(
        connection =>
            connection.from === source.client_id &&
            connection.to === target.client_id
    );

    // Existing connection: remove it.
    if (existingConnection) {
        graph.connections = graph.connections.filter(
            connection => connection !== existingConnection
        );

        finishConnectionSelection(editor);
        renderEditorGraph(editor);
        return;
    }

    // Prevent duplicate relationships in the opposite direction.
    const reverseConnection = graph.connections.some(
        connection =>
            connection.from === target.client_id &&
            connection.to === source.client_id
    );

    if (reverseConnection) {
        console.warn(
            "These positions are already connected in the opposite direction."
        );
        return;
    }

    // Prevent circular reporting relationships.
    if (
        wouldCreateCycle(
            graph,
            source.client_id,
            target.client_id
        )
    ) {
        console.warn(
            "This connection would create a reporting cycle."
        );
        return;
    }

    graph.connections.push({
        client_id: createClientId(),
        from: source.client_id,
        to: target.client_id
    });

    finishConnectionSelection(editor);
    renderEditorGraph(editor);
}


function wouldCreateCycle(graph, sourceId, targetId) {
    // Adding source -> target creates a cycle if
    // target can already reach source.

    const visited = new Set();
    const pending = [targetId];

    while (pending.length > 0) {
        const current = pending.pop();

        if (current === sourceId) {
            return true;
        }

        if (visited.has(current)) {
            continue;
        }

        visited.add(current);

        for (const connection of graph.connections) {
            if (connection.from === current) {
                pending.push(connection.to);
            }
        }
    }

    return false;
}


function finishConnectionSelection(editor) {
    editor.connectionSource = null;

    updateConnectionModeUI(editor);
}


function cancelConnectionMode(editor) {
    editor.connecting = false;
    editor.connectionSource = null;

    editor.elements.positionsContainer
        .querySelectorAll(".is-connection-source")
        .forEach(card => {
            card.classList.remove("is-connection-source");
        });

    updateConnectionModeUI(editor);
}


function updateConnectionModeUI(editor) {
    const { connectButton } = editor.elements;

    connectButton.classList.toggle(
        "is-active",
        editor.connecting
    );

    connectButton.setAttribute(
        "aria-pressed",
        String(editor.connecting)
    );

    if (!editor.connecting) {
        connectButton.textContent = translate("profile.editor.connectPositions", "↗ Connect positions");
    } else if (editor.connectionSource) {
        connectButton.textContent = translate("profile.editor.connectionSelectReporting", "Select reporting position...");
    } else {
        connectButton.textContent = translate("profile.editor.connectionSelectManager", "Select manager...");
    }
}


/*
 * Position selection
 */

function bindPositionSelection(editor) {
    const { positionsContainer } = editor.elements;

    positionsContainer.addEventListener("click", event => {
        const card = event.target.closest(
            ".organization-graph-position"
        );

        if (!card) {
            return;
        }

        const position = editor.state.graph.positions.find(
            item => item.client_id === card.dataset.positionId
        );

        if (!position) {
            return;
        }

        // In connection mode, clicks select positions.
        if (editor.connecting) {
            handleConnectionSelection(editor, position);
            return;
        }

        openPositionEditor(editor, position);
    });
}


function openPositionEditor(editor, position) {
    const { elements } = editor;

    editor.editingPosition = position;
    editor.statusDrafts = createStatusDrafts(position?.statuses);
    editor.dirtyStatusDrafts = new Set();
    editor.locationArea = editor.statusDrafts.open?.location ?? null;
    editor.locationView = editor.statusDrafts.open?.locationView ?? null;

    openEditPositionDialog(
        position,
        elements.form,
        elements.dialog,
        elements.dialogTitle,
        elements.statusSelect,
        editor.statusDrafts
    );

    if (elements.statusSelect.value === "open") {
        editor.showLocationGlobe();
    }
}


function bindLocationGlobe(editor) {
    const {
        dialog,
        locationMap,
        locationStatus,
        locationHelpTrigger,
        locationHelpMessage
    } = editor.elements;
    const closeLocationHelp = bindContextualHelp(
        locationHelpTrigger,
        locationHelpMessage,
        document
    );
    editor.showLocationGlobe = showLocationGlobe;

    dialog.addEventListener("close", () => {
        if (editor.locationGlobe) {
            editor.locationArea = editor.locationGlobe.getArea();
            editor.locationView = editor.locationGlobe.getView();
            editor.locationGlobe.destroy();
            editor.locationGlobe = null;
        }

        editor.locationMountGeneration += 1;
        editor.locationGlobePromise = null;
        locationStatus.hidden = true;
        closeLocationHelp();
    });

    async function showLocationGlobe() {
        if (editor.locationGlobe) {
            requestAnimationFrame(() => editor.locationGlobe?.map.resize());
            return;
        }
        if (editor.locationGlobePromise) return;

        locationStatus.hidden = true;
        const generation = editor.locationMountGeneration;
        const promise = mountGlobe(locationMap, {
            area: editor.locationArea,
            view: editor.locationView,
            drawing: true
        });
        editor.locationGlobePromise = promise;

        try {
            const globe = await promise;
            if (generation !== editor.locationMountGeneration || !dialog.open) {
                globe.destroy();
                return;
            }

            editor.locationGlobe = globe;
            globe.map.on("error", event => {
                console.error("Could not render the position location globe:", event.error);
                locationStatus.textContent = translate("profile.editor.locationGlobeError", "The globe couldn't start because its Canvas renderer or local geographic data is unavailable. Reload the page and try again.");
                locationStatus.hidden = false;
            });
            requestAnimationFrame(() => {
                if (editor.locationGlobe === globe) globe.map.resize();
            });
        } catch (error) {
            console.error("Could not load the position location globe:", error);
            locationStatus.textContent = translate("profile.editor.locationGlobeError", "The globe couldn't start because its Canvas renderer or local geographic data is unavailable. Reload the page and try again.");
            locationStatus.hidden = false;
        } finally {
            if (editor.locationGlobePromise === promise) {
                editor.locationGlobePromise = null;
            }
        }
    }
}


function findPositionCard(editor, clientId) {
    return [
        ...editor.elements.positionsContainer.children
    ].find(
        card => card.dataset.positionId === clientId
    );
}


/*
 * Status selection
 */

function bindStatusSelection(editor) {
    const { statusSelect } = editor.elements;

    statusSelect.addEventListener("change", () => {
        const previousStatus =
            statusSelect.dataset.previousStatus;

        const selectedStatus = statusSelect.value;

        if (previousStatus) {
            captureLocationArea(editor);
            captureLocationView(editor);
            saveStatusDraft(editor, previousStatus);
        }

        updateStatusFields(selectedStatus);
        if (selectedStatus === "open") {
            editor.showLocationGlobe();
        }

        statusSelect.dataset.previousStatus =
            selectedStatus;
    });
}


function updateStatusFields(selectedStatus) {
    document.querySelectorAll("[data-status-fields]")
        .forEach(section => {
            section.hidden =
                section.dataset.statusFields !== selectedStatus;
        });
}


function saveStatusDraft(editor, status) {
    if (!POSITION_STATUSES.includes(status)) {
        return;
    }

    const field = editor.elements.form.elements.namedItem(
        `${status}.information`
    );

    if (!field) {
        return;
    }

    saveInformationDraft(
        editor.statusDrafts,
        status,
        field.value,
        editor.locationArea,
        status === "open" ? editor.locationView : undefined
    );
    editor.dirtyStatusDrafts.add(status);
}


function captureLocationArea(editor) {
    if (editor.locationGlobe) {
        editor.locationArea = editor.locationGlobe.getArea();
    }
}


function captureLocationView(editor) {
    if (editor.locationGlobe) {
        editor.locationView = editor.locationGlobe.getView();
    }
}


function loadStatusInformation(form, position, drafts) {
    const statuses = position?.statuses ?? [];

    for (const status of POSITION_STATUSES) {
        const field = form.elements.namedItem(
            `${status}.information`
        );

        if (!field) {
            continue;
        }

        const statusRecord = statuses.find(
            item => item.status === status
        );

        const information =
            drafts[status]?.information ??
            statusRecord?.information?.information ??
            statusRecord?.information ??
            "";

        field.value =
            typeof information === "string"
                ? information
                : "";
    }
}


/*
 * Position dialog
 */

function openNewPositionDialog(
    form,
    dialog,
    dialogTitle,
    statusSelect
) {
    form.reset();
    resetPositionFormError(form);

    dialogTitle.textContent = translate("profile.editor.positionAddTitle", "Add position");

    statusSelect.value = "open";
    statusSelect.dataset.previousStatus = "open";

    updateStatusFields("open");

    openDialog(dialog);
}


function openEditPositionDialog(
    position,
    form,
    dialog,
    dialogTitle,
    statusSelect,
    drafts
) {
    form.reset();
    resetPositionFormError(form);

    dialogTitle.textContent = translate("profile.editor.positionEditTitle", "Edit position");

    setField(form, "title", position.title);
    setField(form, "description", position.description);

    const currentStatus = getCurrentStatus(position);

    if (!currentStatus) {
        console.error(
            "Position has no current status:",
            position
        );

        return;
    }

    statusSelect.value = currentStatus.status;
    statusSelect.dataset.previousStatus =
        currentStatus.status;

    loadStatusInformation(
        form,
        position,
        drafts
    );

    updateStatusFields(currentStatus.status);

    openDialog(dialog);
}


function resetPositionFormError(form) {
    const formError = form.querySelector("#position-form-error");
    if (!formError) return;
    formError.textContent = "";
    formError.hidden = true;
}


/*
 * Position form
 */

function bindPositionForm(editor) {
    const { form, formError, statusSelect, dialog } = editor.elements;

    form.addEventListener("input", () => {
        formError.hidden = true;
    });

    form.addEventListener("submit", event => {
        event.preventDefault();
        formError.hidden = true;

        captureLocationArea(editor);
        captureLocationView(editor);
        saveStatusDraft(editor, statusSelect.value);

        let position;
        try {
            position = getPositionFromForm(
                form,
                editor.editingPosition,
                editor.statusDrafts,
                editor.dirtyStatusDrafts
            );
        } catch (error) {
            formError.textContent = error.message || translate("profile.editor.positionSaveError", "The position information could not be saved.");
            formError.hidden = false;
            return;
        }

        if (editor.editingPosition) {
            const index = editor.state.graph.positions.findIndex(
                item =>
                    item.client_id ===
                    editor.editingPosition.client_id
            );

            if (index !== -1) {
                editor.state.graph.positions[index] = position;
            }
        } else {
            editor.state.graph.positions.push(position);
        }

        renderEditorGraph(editor);

        closeDialog(dialog);

        editor.editingPosition = null;
        editor.statusDrafts = {};
        editor.dirtyStatusDrafts = new Set();
    });
}


function getPositionFromForm(
    form,
    existingPosition,
    drafts,
    dirtyStatusDrafts
) {
    const selectedStatus = getField(form, "status");

    const title = getField(form, "title");
    const description = getField(form, "description");

    const statuses = existingPosition
        ? [...(existingPosition.statuses ?? [])]
        : [];

    for (const status of POSITION_STATUSES) {
        const draft = drafts[status];
        if (!draft || !dirtyStatusDrafts.has(status)) continue;

        const information = statusInformationForSave(status, draft);
        const index = statuses.findIndex(item => item.status === status);
        if (index !== -1) {
            statuses[index] = {...statuses[index], information};
        } else {
            statuses.push({
                id: createClientId(),
                status,
                information
            });
        }
    }

    let statusRecord = statuses.find(item => item.status === selectedStatus);
    if (!statusRecord) {
        statusRecord = {
            id: createClientId(),
            status: selectedStatus,
            information: statusInformationForSave(selectedStatus, {information: ""})
        };
        statuses.push(statusRecord);
    }

    const information = statusRecord.information;

    // Create a new position.
    if (!existingPosition) {
        return {
            ...createPosition({
                title,
                description,
                status: selectedStatus,
                information
            }),
            statuses,
            current_status_id: statusRecord.id
        };
    }

    // Update an existing position.
    return {
        ...existingPosition,
        title,
        description,
        current_status_id: statusRecord.id,
        statuses
    };
}


/*
 * Form helpers
 */

function getField(form, name) {
    const field = form.elements.namedItem(name);

    if (!field) {
        console.warn(`Form field "${name}" was not found.`);
        return "";
    }

    return field.value;
}


function setField(form, name, value) {
    const field = form.elements.namedItem(name);

    if (!field) {
        console.warn(`Form field "${name}" was not found.`);
        return;
    }

    field.value = value ?? "";
}