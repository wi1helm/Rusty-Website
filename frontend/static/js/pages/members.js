import {postJson} from "../api.js";
import {clearFormErrors, formValues, setFormPending, showFormError} from "../shared/forms.js";
import {translate} from "../shared/locale.js";
import { showTemporaryNotice } from "../shared/temporary_notice.js";

const notice = document.querySelector("[data-temporary-notice]");
if (notice instanceof HTMLElement) {
    showTemporaryNotice(notice);
}

const managementNotice = document.querySelector("[data-management-notice]");

function showManagementNotice(message) {
    if (!managementNotice) return;
    managementNotice.textContent = message;
    managementNotice.hidden = !message;
}

const inviteDialog = document.querySelector("#invite-member-dialog");
const openInviteButton = document.querySelector("#open-invite-dialog");

if (inviteDialog instanceof HTMLDialogElement && openInviteButton instanceof HTMLButtonElement) {
    openInviteButton.addEventListener("click", () => inviteDialog.showModal());

    inviteDialog.querySelectorAll("[data-close-invite-dialog]").forEach((button) => {
        button.addEventListener("click", () => inviteDialog.close());
    });

    inviteDialog.addEventListener("click", (event) => {
        if (event.target === inviteDialog) {
            inviteDialog.close();
        }
    });
}

for (const form of document.querySelectorAll("form[data-api-action]")) {
    form.addEventListener("submit", async (event) => {
        event.preventDefault();
        if (form.dataset.confirm && !window.confirm(form.dataset.confirm)) return;

        clearFormErrors(form);
        showManagementNotice("");
        setFormPending(form, true);

        try {
            const result = await postJson(form.action, formValues(form));
            if (!result.ok) {
                showFormError(form, result.error, managementNotice);
                return;
            }

            const row = form.closest(".member-row");
            if (form.dataset.apiAction === "role") {
                const role = form.elements.namedItem("role");
                const badge = row?.querySelector(".role-badge");
                const selectedOption = role?.selectedOptions?.[0];
                if (badge && role && selectedOption) {
                    badge.textContent = selectedOption.textContent.trim();
                    badge.className = `role-badge role-${role.value}`;
                }
                form.closest("details")?.removeAttribute("open");
                showManagementNotice(translate("members.roleUpdated", "Member role updated."));
            } else if (form.dataset.apiAction === "remove") {
                row?.remove();
                showManagementNotice(translate("members.memberRemoved", "Member removed."));
            } else if (form.dataset.apiAction === "revoke") {
                row?.remove();
                showManagementNotice(translate("members.invitationRevoked", "Invitation revoked."));
            } else if (form.dataset.apiAction === "invite") {
                inviteDialog?.close();
                form.reset();
                showManagementNotice(translate("members.invitationCreated", "Invitation created. Refresh the member list to view and copy its code."));
            }
        } finally {
            setFormPending(form, false);
        }
    });
}

const invitationRows = document.querySelectorAll("[data-invitation-code]");

for (const invitation of invitationRows) {
    const value = invitation.querySelector("[data-code-value]");
    const copyButton = invitation.querySelector("[data-copy-code]");
    const copyStatus = invitation.querySelector("[data-copy-status]");
    if (!(value instanceof HTMLElement) || !(copyButton instanceof HTMLButtonElement)) {
        continue;
    }

    const code = value.textContent?.trim() || "";
    if (!/^[a-f0-9]{32}$/.test(code)) {
        copyButton.disabled = true;
        continue;
    }

    copyButton.addEventListener("click", async () => {
        try {
            await navigator.clipboard.writeText(code);
            if (copyStatus) {
                copyStatus.textContent = translate("members.invitationCopied", "Invitation code copied.");
            }
            copyButton.textContent = translate("members.copied", "Copied");
        } catch {
            if (copyStatus) {
                copyStatus.textContent = translate("members.copyFailed", "Copy failed. Select and copy the code manually.");
            }
        }
    });
}