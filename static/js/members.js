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