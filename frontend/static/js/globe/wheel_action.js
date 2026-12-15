const WHEEL_ZOOM_SENSITIVITY = 250;
const MAX_SURFACE_PROJECTION_ERROR = 1.5;
const PAGE_SCROLL_FACTOR = 0.5;

function wheelDeltaScale(event, canvas, scrollTarget) {
    if (event.deltaMode === 1) return 16;
    if (event.deltaMode === 2) return scrollTarget?.innerHeight || scrollTarget?.clientHeight || canvas.clientHeight || 800;
    return 1;
}

function findWheelScrollTarget(canvas, horizontal, vertical) {
    const view = canvas.ownerDocument?.defaultView;
    let ancestor = canvas.parentElement;
    while (ancestor) {
        const style = view?.getComputedStyle?.(ancestor);
        const overflowX = style?.overflowX ?? style?.overflow;
        const overflowY = style?.overflowY ?? style?.overflow;
        const canScrollHorizontally = horizontal !== 0 && /^(auto|scroll|overlay)$/.test(overflowX)
            && ancestor.scrollWidth > ancestor.clientWidth;
        const canScrollVertically = vertical !== 0 && /^(auto|scroll|overlay)$/.test(overflowY)
            && ancestor.scrollHeight > ancestor.clientHeight;
        if (canScrollHorizontally || canScrollVertically) return ancestor;
        ancestor = ancestor.parentElement;
    }
    return view;
}

export function createGlobeWheelAction({canvas, map, zoomCooldown, canZoom = () => true}) {
    const pageScrollTarget = canvas.ownerDocument?.defaultView;
    const scrollPage = (event) => {
        const shiftWheelUsesHorizontalAxis = event.shiftKey && event.deltaX === 0;
        const horizontal = event.deltaX + (shiftWheelUsesHorizontalAxis ? event.deltaY : 0);
        const vertical = shiftWheelUsesHorizontalAxis ? 0 : event.deltaY;
        const scrollTarget = findWheelScrollTarget(canvas, horizontal, vertical);
        if (!scrollTarget || typeof scrollTarget.scrollBy !== "function") return false;
        const scale = wheelDeltaScale(event, canvas, scrollTarget) * PAGE_SCROLL_FACTOR;
        const left = horizontal * scale;
        const top = vertical * scale;
        if (left === 0 && top === 0) return false;
        event.preventDefault();
        scrollTarget.scrollBy({left, top, behavior: "auto"});
        return true;
    };

    return (event) => {
        if (event.ctrlKey || event.metaKey) return false;
        if ((event.deltaY === 0 && event.deltaX === 0) || event.shiftKey
            || !zoomCooldown.canZoom() || !canZoom()) return scrollPage(event);

        const bounds = canvas.getBoundingClientRect();
        const point = [event.clientX - bounds.left, event.clientY - bounds.top];
        let around;
        let projectedPoint;
        try {
            around = map.unproject(point);
            if (!around || !Number.isFinite(around.lng) || !Number.isFinite(around.lat)
                || around.lat < -90 || around.lat > 90) return scrollPage(event);
            projectedPoint = map.project([around.lng, around.lat]);
        } catch {
            return scrollPage(event);
        }
        if (!projectedPoint || !Number.isFinite(projectedPoint.x) || !Number.isFinite(projectedPoint.y)
            || Math.hypot(projectedPoint.x - point[0], projectedPoint.y - point[1]) > MAX_SURFACE_PROJECTION_ERROR) {
            return scrollPage(event);
        }

        event.preventDefault();
        event.stopPropagation();
        const deltaScale = wheelDeltaScale(event, canvas, pageScrollTarget);
        const delta = event.deltaY * deltaScale;
        map.zoomTo(map.getZoom() - delta / WHEEL_ZOOM_SENSITIVITY, {duration: 160});
        return true;
    };
}