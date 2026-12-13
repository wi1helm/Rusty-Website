const DEFAULT_WEIGHTS = {
    pointerMovement: 0.15,
    pointerInside: 0.25,
    drawingMode: 0.35,
    globeDrag: 2,
    drawingAction: 1.25,
    mapZoom: 2,
    pageScroll: 2.2,
    wheelMap: 0.3,
    wheelPage: 0.25,
};

const DEFAULT_OPTIONS = {
    enabled: true,
    threshold: 1,
    decayMs: 2400,
    scoreCap: 5,
    opposingScoreDecay: 0.35,
    pointerActivityMs: 900,
    wheelCorrelationMs: 700,
    wheelZoomSensitivity: 250,
    debug: false,
};

function clockNow() {
    return globalThis.performance?.now?.() ?? Date.now();
}

/** Estimates whether an unmodified wheel gesture is intended for the globe or page. */
export class GlobeInteractionIntent {
    constructor(options = {}) {
        const config = typeof options === 'boolean'
            ? {enabled: options}
            : options && typeof options === 'object' ? options : {};
        this.options = {...DEFAULT_OPTIONS, ...config};
        this.options.weights = {...DEFAULT_WEIGHTS, ...config.weights};
        this.clock = typeof config.clock === 'function' ? config.clock : clockNow;
        this.onStateChange = typeof config.onStateChange === 'function' ? config.onStateChange : null;
        this.lastDecayAt = null;
        this.lastWheelAt = null;
        this.lastWheelIntent = null;
        this.lastPointerPosition = null;
        this.state = {
            mapScore: 0,
            pageScore: 0,
            lastInteraction: null,
            lastPointerMovement: null,
            lastGlobeDrag: null,
            lastDrawingAction: null,
            lastMapZoom: null,
            lastPageScroll: null,
            currentGesture: null,
        };
    }

    get wheelZoomSensitivity() {
        return this.options.wheelZoomSensitivity;
    }

    _time(value) {
        return Number.isFinite(value) ? value : this.clock();
    }

    _decay(time) {
        if (this.lastDecayAt !== null) {
            const elapsed = Math.max(0, time - this.lastDecayAt);
            const factor = Math.exp(-elapsed / Math.max(1, this.options.decayMs));
            this.state.mapScore *= factor;
            this.state.pageScore *= factor;
        }
        this.lastDecayAt = Math.max(this.lastDecayAt ?? time, time);
    }

    _snapshot() {
        return {
            ...this.state,
            lastInteraction: this.state.lastInteraction ? {...this.state.lastInteraction} : null,
            currentGesture: this.state.currentGesture ? {...this.state.currentGesture} : null,
        };
    }

    _notify(reason) {
        const snapshot = {...this._snapshot(), reason};
        this.onStateChange?.(snapshot);
        if (this.options.debug) console.debug('[GlobeInteractionIntent]', snapshot);
    }

    getState(time) {
        this._decay(this._time(time));
        return this._snapshot();
    }

    _signal(signal, category, stateKey, time) {
        this._decay(time);
        const scoreKey = `${category}Score`;
        const opposingScoreKey = `${category === 'map' ? 'page' : 'map'}Score`;
        this.state[scoreKey] = Math.min(this.options.scoreCap, this.state[scoreKey] + this.options.weights[signal]);
        this.state[opposingScoreKey] *= this.options.opposingScoreDecay;
        this.state[stateKey] = time;
        this.state.lastInteraction = {type: signal, time};
        this.state.currentGesture = {type: signal, time};
        this._notify(signal);
    }

    recordPointerMovement(event, time) {
        const timestamp = this._time(time);
        const position = [event?.clientX, event?.clientY];
        if (position.every(Number.isFinite)) {
            const moved = !this.lastPointerPosition
                || Math.hypot(position[0] - this.lastPointerPosition[0], position[1] - this.lastPointerPosition[1]) >= 2;
            if (!moved) return;
            this.lastPointerPosition = position;
        }
        this._decay(timestamp);
        this.state.lastPointerMovement = timestamp;
    }

    recordGlobeDrag(time) {
        this._signal('globeDrag', 'map', 'lastGlobeDrag', this._time(time));
    }

    recordDrawingAction(time) {
        this._signal('drawingAction', 'map', 'lastDrawingAction', this._time(time));
    }

    recordMapZoom(time) {
        this._signal('mapZoom', 'map', 'lastMapZoom', this._time(time));
    }

    recordPageScroll(time) {
        const timestamp = this._time(time);
        if (this.lastWheelAt === null || this.lastWheelIntent !== 'page'
            || timestamp - this.lastWheelAt > this.options.wheelCorrelationMs) return false;
        this._signal('pageScroll', 'page', 'lastPageScroll', timestamp);
        return true;
    }

    predictWheel(event, {time, pointerInside = true, mode = 'navigate'} = {}) {
        const timestamp = this._time(time);
        this._decay(timestamp);
        const modified = Boolean(event?.ctrlKey || event?.metaKey);
        let intent = 'page';

        if (modified) {
            intent = 'map';
        } else if (this.options.enabled) {
            const pointerActivity = this.state.lastPointerMovement !== null
                && timestamp - this.state.lastPointerMovement <= this.options.pointerActivityMs;
            const contextualMapScore = this.state.mapScore
                + (pointerInside ? this.options.weights.pointerInside : 0)
                + (pointerActivity ? this.options.weights.pointerMovement : 0)
                + (mode === 'draw' ? this.options.weights.drawingMode : 0);
            if (contextualMapScore - this.state.pageScore >= this.options.threshold) intent = 'map';
        }

        this.lastWheelAt = timestamp;
        this.lastWheelIntent = intent;
        const scoreKey = `${intent}Score`;
        this.state[scoreKey] = Math.min(this.options.scoreCap,
            this.state[scoreKey] + this.options.weights[intent === 'map' ? 'wheelMap' : 'wheelPage']);
        this.state.lastInteraction = {type: 'wheel', intent, time: timestamp};
        this.state.currentGesture = {
            type: 'wheel',
            intent,
            modified,
            pointerInside,
            mode,
            time: timestamp,
        };
        this._notify(`wheel:${intent}`);
        return intent;
    }
}