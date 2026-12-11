import { showTemporaryNotice } from "./shared/temporary-notice.js";

const notice = document.querySelector("[data-temporary-notice]");
if (notice instanceof HTMLElement) {
    showTemporaryNotice(notice);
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
                copyStatus.textContent = "Invitation code copied.";
            }
            copyButton.textContent = "Copied";
        } catch {
            if (copyStatus) {
                copyStatus.textContent = "Copy failed. Select and copy the code manually.";
            }
        }
    });
}