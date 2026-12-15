/* =========================================================
   profile/image_upload.js  (EDITOR only)
   Banner and logo upload modal.
========================================================= */

import { $, $$ } from "../shared/helpers.js";
import {postMultipart} from "../api.js";
import {showStatus} from "./status.js";
import {translate} from "../shared/locale.js";


const ALLOWED_TYPES = ["image/jpeg", "image/png", "image/webp"];
const MAX_FILE_SIZE = 10 * 1024 * 1024;


export function initImageUpload() {
    const modal = $("#image-upload-modal");
    const input = $("#image-upload-input");
    const preview = $("#image-upload-preview");
    const previewImage = preview ? $("img", preview) : null;
    const title = $("#image-upload-title");
    const description = $("#image-upload-description");
    const errorMessage = $("#image-upload-error");
    const closeButton = $(".image-upload-close");
    const cancelButton = $("#image-upload-cancel");
    const submitButton = $("#image-upload-submit");
    const dropzone = $(".image-upload-dropzone");

    let currentImageType = null;
    let currentUploadUrl = null;
    let selectedFile = null;
    let previewObjectUrl = null;
    let previouslyFocused = null;

    function revokePreviewUrl() {
        if (previewObjectUrl) {
            URL.revokeObjectURL(previewObjectUrl);
            previewObjectUrl = null;
        }
    }

    function showUploadError(message) {
        if (errorMessage) {
            errorMessage.textContent = message;
            errorMessage.hidden = false;
        }
    }

    function clearUploadError() {
        if (errorMessage) {
            errorMessage.textContent = "";
            errorMessage.hidden = true;
        }
    }

    function clearPreview() {
        revokePreviewUrl();

        if (previewImage) {
            previewImage.removeAttribute("src");
        }

        if (preview) {
            preview.hidden = true;
        }
    }

    function closeModal() {
        if (modal) {
            modal.hidden = true;
        }

        selectedFile = null;
        currentImageType = null;
        currentUploadUrl = null;

        if (input) {
            input.value = "";
        }

        if (submitButton) {
            submitButton.disabled = false;
        }

        clearPreview();

        if (previouslyFocused) {
            previouslyFocused.focus();
            previouslyFocused = null;
        }
    }

    function openModal(editor) {
        if (!modal || !input || !preview || !previewImage) {
            console.error("Profile image upload UI is missing.");
            return;
        }

        previouslyFocused = editor;
        currentImageType = editor.dataset.imageType;
        currentUploadUrl = editor.dataset.uploadUrl;
        selectedFile = null;
        clearUploadError();

        input.value = "";
        clearPreview();

        if (currentImageType === "logo") {
            title.textContent = translate("profile.editor.uploadLogo", "Upload logo");
            description.textContent = translate("profile.editor.logoRecommendation", "Choose a square image. Recommended size: 400 × 400 pixels.");
        } else if (currentImageType === "banner") {
            title.textContent = translate("profile.editor.uploadBanner", "Upload banner");
            description.textContent = translate("profile.editor.bannerRecommendation", "Choose a banner image. Recommended size: 1500 × 500 pixels.");
        } else {
            return;
        }

        preview.dataset.imageType = currentImageType;
        modal.hidden = false;

        if (closeButton) {
            closeButton.focus();
        }
    }

    function selectFile(file) {
        if (!file) {
            return;
        }

        selectedFile = null;
        clearUploadError();
        clearPreview();

        if (!ALLOWED_TYPES.includes(file.type)) {
            if (input) {
                input.value = "";
            }

            showUploadError(translate("profile.editor.imageTypeError", "Please choose a JPEG, PNG, or WebP image."));
            return;
        }

        if (file.size > MAX_FILE_SIZE) {
            if (input) {
                input.value = "";
            }

            showUploadError(translate("profile.editor.imageSizeError", "Please choose an image that is 10 MiB or smaller."));
            return;
        }

        selectedFile = file;
        previewObjectUrl = URL.createObjectURL(file);
        previewImage.src = previewObjectUrl;
        preview.hidden = false;
    }


    /* ---------- Open triggers ---------- */

    $$(".profile-image-editor").forEach(editor => {
        editor.addEventListener("click", () => openModal(editor));

        editor.addEventListener("keydown", event => {
            if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                openModal(editor);
            }
        });
    });


    /* ---------- Close triggers ---------- */

    if (closeButton) closeButton.addEventListener("click", closeModal);
    if (cancelButton) cancelButton.addEventListener("click", closeModal);

    if (modal) {
        modal.addEventListener("click", event => {
            if (event.target === modal) {
                closeModal();
            }
        });
    }

    // Native <dialog's handle Escape themselves; this overlay is custom.
    document.addEventListener("keydown", event => {
        if (event.key === "Escape" && modal && !modal.hidden) {
            event.preventDefault();
            closeModal();
        }
    });


    /* ---------- File selection ---------- */

    if (input) {
        input.addEventListener("change", () => {
            const file = input.files?.[0];

            if (file) {
                selectFile(file);
            }
        });
    }

    if (dropzone) {
        dropzone.addEventListener("dragover", event => {
            event.preventDefault();
            dropzone.classList.add("dragging");
        });

        dropzone.addEventListener("dragleave", event => {
            if (event.relatedTarget && dropzone.contains(event.relatedTarget)) {
                return;
            }

            dropzone.classList.remove("dragging");
        });

        dropzone.addEventListener("drop", event => {
            event.preventDefault();
            dropzone.classList.remove("dragging");

            const file = event.dataTransfer?.files?.[0];

            if (file) {
                selectFile(file);
            }
        });
    }


    /* ---------- Upload ---------- */

    if (submitButton) {
        submitButton.addEventListener("click", async () => {
            if (!selectedFile) {
                showUploadError(translate("profile.editor.imageRequired", "Please choose an image first."));
                return;
            }

            if (!currentUploadUrl || !currentImageType) {
                showUploadError(translate("profile.editor.imageConfigError", "The image upload configuration is missing."));
                return;
            }

            submitButton.disabled = true;
            clearUploadError();

            try {
                const formData = new FormData();
                formData.append("image", selectedFile);
                formData.append("image_type", currentImageType);

                const result = await postMultipart(currentUploadUrl, formData);
                if (!result.ok) {
                    showUploadError(result.error.message);
                    return;
                }

                const uploadedImageType = currentImageType;
                const image = previouslyFocused?.querySelector("img");
                if (image) {
                    const previousUrl = image.dataset.uploadPreviewUrl;
                    const nextUrl = URL.createObjectURL(selectedFile);
                    if (previousUrl) {
                        image.addEventListener("load", () => URL.revokeObjectURL(previousUrl), {once: true});
                    }
                    image.dataset.uploadPreviewUrl = nextUrl;
                    image.src = nextUrl;
                }
                closeModal();
                showStatus(uploadedImageType === "logo" ? "profile.editor.imageUploadedLogo" : "profile.editor.imageUploadedBanner", uploadedImageType === "logo" ? "Logo updated." : "Banner updated.");
            } catch {
                showUploadError(translate("profile.editor.imageUploadError", "Failed to upload image. Please try again."));
            } finally {
                submitButton.disabled = false;
            }
        });
    }
}