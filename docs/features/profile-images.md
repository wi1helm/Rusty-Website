# From image upload to stored profile image

The profile editor accepts organization logos and banners, but the browser’s file picker is only the first gate. The server receives untrusted bytes, checks that the file is a supported and decodable image that fits the selected slot, converts it to the application’s stored representation, and then updates object storage and profile metadata.

## The upload path

The browser checks the selected file’s declared MIME type and size to give quick feedback, then sends `image_type` and the binary `image` field as multipart form data. The server streams the image in chunks and rejects it once it exceeds 10 MiB; it does not need to buffer an unbounded upload before applying the image-specific limit.

```mermaid
flowchart LR
    Select["Browser file selection"] --> Preflight["MIME and size preflight"]
    Preflight --> Multipart["Multipart upload"]
    Multipart --> Stream["Stream with 10 MiB limit"]
    Stream --> Validate["Check type, bytes, decode, dimensions"]
    Validate --> Normalize["Resize if needed and encode WebP"]
    Normalize --> Object["Store image object"]
    Object --> Database["Update profile image metadata"]
```

Client checks improve feedback but are not a security boundary: a client can bypass them or send inconsistent headers. The server independently checks the multipart shape, image type, declared content type, actual bytes, decoded image, and dimensions before storing anything.

## Why slot-specific validation exists

Logo and banner are different display slots, so they have different minimum sizes, aspect ratios, and output bounds. Both have an input ceiling of 25 million pixels and dimensions are bounded before full image decoding. The rules are defined by `ImageType::rules()` in [`src/storage/database/repositories/profile.rs`](../../src/storage/database/repositories/profile.rs).

| Slot | Minimum dimensions | Maximum dimensions | Aspect ratio (width ÷ height) | Maximum output |
| --- | --- | --- | --- | --- |
| Logo | 200 × 200 | 5000 × 5000 | 0.75–1.33 | 1024 × 1024 |
| Banner | 800 × 200 | 5000 × 2500 | 2–5 | 2048 × 1024 |

The server accepts JPEG, PNG, and WebP input only when the declared media type matches the detected image format. It then decodes the data, checks the selected slot’s dimensions and aspect ratio, and rejects malformed or oversized inputs. These checks bound processing and storage inputs and ensure the file is suitable for the requested image slot. The exact product rationale behind each numeric threshold is not recorded: **TODO: unclear, ask the owner**.

## Why every stored image becomes WebP

[`src/api/profile/image/normalizer.rs`](../../src/api/profile/image/normalizer.rs) resizes images that exceed the output bounds and re-encodes the pixels as lossless WebP. The storage key uses a `.webp` suffix and the stored content type is `image/webp`, regardless of whether the accepted upload started as JPEG, PNG, or WebP. The read route serves the normalized content as WebP.

This gives storage and serving one canonical image format. The code establishes that behavior, but it does not record why WebP was selected over another canonical format or why lossless encoding was chosen: **TODO: unclear, ask the owner**. Avoid presenting a guessed historical rationale as a project decision.

After encoding, the server stores the object and updates the profile’s image metadata. If the metadata update fails, it attempts to delete the newly stored object; after a successful replacement, it removes the previous non-default image. Concurrent replacements are a separate reliability concern tracked as `AUDIT-011` in the [work items](../work-items.md).

## Source map

- [`frontend/static/js/profile/image_upload.js`](../../frontend/static/js/profile/image_upload.js) — file picker, client-side preflight, preview, and multipart submission.
- [`src/api/profile/image/image.rs`](../../src/api/profile/image/image.rs) — multipart parsing, streaming limit, authorization, and storage/persistence sequence.
- [`src/api/profile/image/validator.rs`](../../src/api/profile/image/validator.rs) — media type, format, decode, dimensions, pixels, and aspect ratio checks.
- [`src/api/profile/image/normalizer.rs`](../../src/api/profile/image/normalizer.rs) — resizing and WebP encoding.
- [`src/storage/database/repositories/profile.rs`](../../src/storage/database/repositories/profile.rs) — logo/banner rules and persisted image metadata.
- [API contract](../backend/api-contract.md) — why upload uses multipart while other mutations use JSON.