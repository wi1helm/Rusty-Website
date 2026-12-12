const searchForm = document.querySelector("#search-form");

if (searchForm) {
    const stages = [...document.querySelectorAll(".search-stage")];
    const progressSteps = [...document.querySelectorAll("[data-progress-step]")];
    const addressField = document.querySelector("#starting-address");
    const keywordField = document.querySelector("#search-keyword");
    const depthField = document.querySelector("#search-depth");
    const depthValue = document.querySelector("#depth-value");
    const workmapSection = document.querySelector("#workmap-section");
    const workmapPreview = document.querySelector("#workmap-preview");
    const workmapStatus = document.querySelector("#workmap-status");
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

    function scrollTo(element) {
        element.scrollIntoView({
            behavior: reducedMotion.matches ? "auto" : "smooth",
            block: "center",
        });
    }

    function setCurrentStep(stepNumber) {
        progressSteps.forEach((step) => {
            const stepValue = Number(step.dataset.progressStep);
            step.classList.toggle("is-current", stepValue === stepNumber);
            step.classList.toggle("is-complete", stepValue < stepNumber);

            if (stepValue === stepNumber) {
                step.setAttribute("aria-current", "step");
            } else {
                step.removeAttribute("aria-current");
            }
        });
    }

    function validateField(field, label) {
        field.setCustomValidity("");

        if (!field.value.trim()) {
            field.setCustomValidity(`Please enter ${label}.`);
            field.reportValidity();
            return false;
        }

        return true;
    }

    function advanceTo(stepNumber) {
        const stage = stages.find((item) => Number(item.dataset.stage) === stepNumber);
        setCurrentStep(stepNumber);
        scrollTo(stage);
    }

    [addressField, keywordField].forEach((field) => {
        field.addEventListener("input", () => field.setCustomValidity(""));
    });

    document.querySelectorAll("[data-next]").forEach((button) => {
        button.addEventListener("click", () => {
            const currentStage = Number(button.closest("[data-stage]").dataset.stage);
            const field = currentStage === 1 ? addressField : keywordField;
            const label = currentStage === 1 ? "your starting address" : "a keyword";

            if (validateField(field, label)) {
                advanceTo(Number(button.dataset.next));
            }
        });
    });

    document.querySelectorAll("[data-previous]").forEach((button) => {
        button.addEventListener("click", () => advanceTo(Number(button.dataset.previous)));
    });

    depthField.addEventListener("input", () => {
        depthValue.textContent = `${depthField.value}%`;
    });

    searchForm.addEventListener("submit", (event) => {
        event.preventDefault();

        if (!validateField(addressField, "your starting address")) {
            advanceTo(1);
            return;
        }

        if (!validateField(keywordField, "a keyword")) {
            advanceTo(2);
            return;
        }

        setCurrentStep(3);
        workmapSection.hidden = false;
        workmapSection.classList.add("is-visible");
        workmapPreview.classList.remove("is-building");

        const paths = [...workmapPreview.querySelectorAll(".map-stroke")];
        paths.forEach((path, index) => {
            const length = path.getTotalLength();
            path.style.strokeDasharray = `${length}`;
            path.style.strokeDashoffset = `${length}`;
            path.style.setProperty("--path-length", length);
            path.style.setProperty("--draw-delay", `${index * 0.16}s`);
        });

        workmapStatus.textContent = "Drawing your empty workmap preview…";
        scrollTo(workmapSection);

        window.requestAnimationFrame(() => {
            workmapPreview.classList.add("is-building");

            if (reducedMotion.matches) {
                workmapStatus.textContent = "Empty preview ready. No search results have been loaded.";
                return;
            }

            window.setTimeout(() => {
                workmapStatus.textContent = "Empty preview ready. No search results have been loaded.";
            }, 2400);
        });
    });
}