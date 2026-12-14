export function formValues(form) {
    return Object.fromEntries(new FormData(form));
}

export function clearFormErrors(form) {
    form.querySelectorAll("[data-field-error]").forEach((message) => {
        message.textContent = "";
        message.hidden = true;
    });
    form.querySelectorAll("[aria-invalid='true']").forEach((control) => {
        control.removeAttribute("aria-invalid");
    });
    const generalMessage = form.querySelector("[data-form-error]");
    if (generalMessage) {
        generalMessage.textContent = "";
        generalMessage.hidden = true;
    }
}

export function showFormError(form, error, fallback = null) {
    let hasFieldMessage = false;

    for (const [field, reason] of Object.entries(error.fields ?? {})) {
        const message = [...form.querySelectorAll("[data-field-error]")]
            .find((element) => element.dataset.fieldError === field);
        const control = form.elements.namedItem(field);
        if (control instanceof Element) control.setAttribute("aria-invalid", "true");
        if (!message) continue;

        message.textContent = reason;
        message.hidden = false;
        hasFieldMessage = true;
    }

    if (hasFieldMessage) return;

    const generalMessage = form.querySelector("[data-form-error]") ?? fallback;
    if (generalMessage) {
        generalMessage.textContent = error.message;
        generalMessage.hidden = false;
    }
}

export function setFormPending(form, pending) {
    const submitButton = form.querySelector("button[type='submit'], input[type='submit']");
    if (submitButton) submitButton.disabled = pending;
}