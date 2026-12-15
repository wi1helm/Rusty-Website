import {postJson} from "../api.js";
import {clearFormErrors, setFormPending, showFormError} from "../shared/forms.js";
import {translate} from "../shared/locale.js";

const logoutForm = document.querySelector("#logout-form");

logoutForm?.addEventListener("submit", async (event) => {
    event.preventDefault();
    clearFormErrors(logoutForm);
    setFormPending(logoutForm, true);

    try {
        const result = await postJson(logoutForm.action, {});
        if (!result.ok) {
            showFormError(logoutForm, result.error);
            return;
        }

        if (typeof result.data?.redirectTo === "string") {
            window.location.assign(result.data.redirectTo);
            return;
        }

        showFormError(logoutForm, {message: translate("client.error.logout", "Could not finish signing out. Please try again.")});
    } finally {
        setFormPending(logoutForm, false);
    }
});