export function showTemporaryNotice(notice, browserWindow = window) {
    const url = new URL(browserWindow.location.href);
    if (url.searchParams.has("notice")) {
        url.searchParams.delete("notice");
        browserWindow.history.replaceState(browserWindow.history.state, "", url.toString());
    }

    browserWindow.setTimeout(() => {
        notice.classList.add("is-dismissing");
        browserWindow.setTimeout(() => notice.remove(), 250);
    }, 5000);
}