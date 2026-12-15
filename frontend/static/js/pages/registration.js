import {postJson} from "../api.js";
import {clearFormErrors, formValues, setFormPending, showFormError} from "../shared/forms.js";

const form = document.querySelector("#registration-form");

form?.addEventListener("submit", async (event) => {
    event.preventDefault();
    clearFormErrors(form);
    setFormPending(form, true);

    try {
        const result = await postJson(form.action, formValues(form));
        if (!result.ok) {
            showFormError(form, result.error);
            return;
        }

        if (typeof result.data?.redirectTo === "string") {
            window.location.assign(result.data.redirectTo);
            return;
        }

        showFormError(form, {message: "The next page could not be opened. Please try again."});
    } finally {
        setFormPending(form, false);
    }
});