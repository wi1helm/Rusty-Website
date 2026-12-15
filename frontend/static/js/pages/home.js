import {mountGlobe} from "../globe/index.js";
import {bindContextualHelp} from "../shared/contextual_help.js";
import {translate} from "../shared/locale.js";

const elements = {
    globe: document.querySelector("#home-globe"),
    globeStatus: document.querySelector("#globe-status"),
    locationHelpTrigger: document.querySelector("#home-location-help-trigger"),
    locationHelpMessage: document.querySelector("#home-location-guidance"),
    continueButton: document.querySelector("#continue-button"),
    keywordStage: document.querySelector("#keyword-stage"),
    keywordForm: document.querySelector("#keyword-search-form"),
    keywordInput: document.querySelector("#search-keywords"),
    backButton: document.querySelector("#back-to-area"),
    resultsStage: document.querySelector("#results-stage"),
    resultsHeading: document.querySelector("#workmap-title"),
    resultsSummary: document.querySelector("#results-summary"),
    progressSteps: [...document.querySelectorAll("[data-search-step]")],
};

bindContextualHelp(
    elements.locationHelpTrigger,
    elements.locationHelpMessage,
    document
);

const stepOrder = ["area", "keywords", "results"];
const scrollBehavior = window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ? "auto"
    : "smooth";

function setCurrentStep(step) {
    const currentIndex = stepOrder.indexOf(step);

    for (const item of elements.progressSteps) {
        const index = stepOrder.indexOf(item.dataset.searchStep);
        const isCurrent = index === currentIndex;
        item.classList.toggle("is-current", isCurrent);
        item.classList.toggle("is-complete", index < currentIndex);

        if (isCurrent) item.setAttribute("aria-current", "step");
        else item.removeAttribute("aria-current");
    }
}

function scrollTo(element) {
    element.scrollIntoView({behavior: scrollBehavior, block: "start"});
}

function setAreaStatus(hasArea) {
    elements.continueButton.disabled = !hasArea;
    elements.globeStatus.textContent = hasArea
        ? translate("home.area.statusSelected", "Area selected. Continue to add keywords.")
        : translate("home.area.statusDraw", "Draw and close an area to continue.");
    elements.globeStatus.dataset.state = hasArea ? "selected" : "ready";
}

elements.continueButton.addEventListener("click", () => {
    elements.keywordStage.hidden = false;
    setCurrentStep("keywords");
    scrollTo(elements.keywordStage);
    elements.keywordInput.focus({preventScroll: true});
});

elements.backButton.addEventListener("click", () => {
    setCurrentStep("area");
    scrollTo(document.querySelector("#area-stage"));
});

elements.keywordInput.addEventListener("input", () => {
    elements.keywordInput.setCustomValidity("");
});

elements.keywordForm.addEventListener("submit", event => {
    event.preventDefault();
    const keywords = elements.keywordInput.value.trim();
    elements.keywordInput.setCustomValidity(keywords ? "" : translate("home.keyword.required", "Enter a job title or keyword."));

    if (!keywords) {
        elements.keywordInput.reportValidity();
        return;
    }

    elements.keywordInput.value = keywords;
    elements.resultsSummary.textContent = translate("home.results.summary", "Preview for “{keywords}”. The map and organization profiles are sample content only; search is not connected yet.", {keywords});
    elements.resultsStage.hidden = false;
    elements.resultsStage.classList.add("is-visible");
    setCurrentStep("results");
    scrollTo(elements.resultsStage);
    elements.resultsHeading.focus({preventScroll: true});
});

try {
    const globe = await mountGlobe(elements.globe, {
        drawing: true,
        onAreaChange: area => setAreaStatus(Boolean(area)),
    });

    const setReadyStatus = () => setAreaStatus(Boolean(globe.getArea()));
    if (globe.map.loaded()) setReadyStatus();
    else globe.map.once("load", setReadyStatus);

    globe.map.on("error", event => {
        console.error("Could not render the globe", event.error);
        if (elements.globeStatus.dataset.state !== "ready"
            && elements.globeStatus.dataset.state !== "selected") {
            elements.globeStatus.textContent = translate("home.error.globe", "The globe couldn't start because its Canvas renderer or local geographic data is unavailable. Reload the page and try again.");
            elements.globeStatus.dataset.state = "error";
        }
    });
} catch (error) {
    console.error("Could not initialize the globe", error);
    elements.globeStatus.textContent = translate("home.error.globe", "The globe couldn't start because its Canvas renderer or local geographic data is unavailable. Reload the page and try again.");
    elements.globeStatus.dataset.state = "error";
}