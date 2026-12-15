const DEFAULT_COOLDOWN_MS = 500;

function currentTime() {
    return globalThis.performance?.now?.() ?? Date.now();
}

export class WheelZoomCooldown {
    constructor({cooldownMs = DEFAULT_COOLDOWN_MS, clock = currentTime} = {}) {
        this.cooldownMs = Math.max(0, cooldownMs);
        this.clock = clock;
        this.lastNonZoomIntentAt = null;
    }

    recordPageScroll(time = this.clock()) {
        this.lastNonZoomIntentAt = time;
    }

    recordDrawingComplete(time = this.clock()) {
        this.lastNonZoomIntentAt = time;
    }

    canZoom(time = this.clock()) {
        return this.lastNonZoomIntentAt === null
            || time - this.lastNonZoomIntentAt >= this.cooldownMs;
    }
}