export function bindContextualHelp(trigger, message, ownerDocument) {
    const close = () => {
        message.hidden = true;
        trigger.setAttribute("aria-expanded", "false");
    };

    trigger.addEventListener("click", event => {
        event.stopPropagation();
        const opening = message.hidden;
        message.hidden = !opening;
        trigger.setAttribute("aria-expanded", String(opening));
    });

    ownerDocument.addEventListener("click", event => {
        if (!trigger.contains(event.target)) close();
    });

    ownerDocument.addEventListener("keydown", event => {
        if (event.key !== "Escape" || message.hidden) return;
        event.preventDefault();
        close();
        trigger.focus();
    });

    return close;
}