// Regionträd. Punkter och regioner är skilda saker.
//   points[id]  = [lon, lat]
//   region      = { id, name, parent, children, rings, minZoom }
//   rings       = lista av polygoner, varje polygon är en lista av punkt-id:n
//                 (sista kopplas automatiskt till första)
// Regel: inom en region får ett punkt-id bara finnas i EN ring.
// Trädet vet inget om kartor.

export class RegionTree {
    #listeners = new Set();
    #hasRoot = false;

    /** @param {{points: number[][], regions: Object<string, {name: string, parent: string|null, rings: number[][], minZoom?: number}>}} data */
    constructor({points, regions}) {
        this.points = [...points];
        this.regions = new Map();
        this.rootId = null;
        for (const [id, r] of Object.entries(regions)) this.#insert({...r, id});
        if (!this.#hasRoot) throw new Error('Trädet saknar rot (region med parent: null)');
    }

    #checkRegionParent(id, parent) {
        if (typeof id !== 'string') throw new Error('Region-id måste vara en sträng');
        if (this.regions.has(id)) throw new Error(`Regionen finns redan: ${id}`);
        if (parent === null) {
            if (this.#hasRoot) throw new Error('Trädet har redan en rot');
        } else if (!this.regions.has(parent)) {
            throw new Error(`Okänd förälder: ${parent}`);
        }
    }

    #insert({id, name = id, parent = null, rings = [], minZoom = 0}) {
        this.#checkRegionParent(id, parent);
        this.#checkRings(rings);
        this.regions.set(id, {id, name, parent, children: [], rings, minZoom});
        if (parent === null) {
            this.rootId = id;
            this.#hasRoot = true;
        } else {
            this.regions.get(parent).children.push(id);
        }
    }

    #checkRings(rings) {
        if (!Array.isArray(rings)) throw new Error('Ringarna måste vara en lista');
        const used = new Set();
        for (const ring of rings) {
            if (!Array.isArray(ring) || ring.length < 3) throw new Error('En ring behöver minst 3 punkter');
            const ringPoints = new Set();
            for (const id of ring) {
                if (!Number.isInteger(id) || id < 0 || id >= this.points.length) {
                    throw new Error(`Okänd punkt: ${id}`);
                }
                if (used.has(id)) throw new Error(`Punkt ${id} finns i två ringar i samma region`);
                ringPoints.add(id);
            }
            for (const id of ringPoints) used.add(id);
        }
    }

    #emit() {
        for (const fn of this.#listeners) fn();
    }

    onChange(fn) {
        this.#listeners.add(fn);
        return () => this.#listeners.delete(fn);
    }

    get(id) {
        return this.regions.get(id);
    }

    children(id) {
        return this.regions.get(id).children.map((c) => this.regions.get(c));
    }

    depth(id) {
        let d = 0;
        for (let r = this.regions.get(id); r.parent !== null; r = this.regions.get(r.parent)) d++;
        return d;
    }

    /** Ny punkt sist i listan. Returnerar id (= index). */
    addPoint(lonLat) {
        return this.points.push(lonLat) - 1;
    }

    addRegion(region) {
        this.#insert(region);
        this.#emit();
    }

    /** Tar bort regionen och alla dess underregioner. */
    removeRegion(id) {
        if (id === this.rootId) throw new Error('Roten kan inte tas bort');
        const r = this.regions.get(id);
        if (!r) return;
        for (const c of [...r.children]) this.removeRegion(c);
        const parent = this.regions.get(r.parent);
        parent.children = parent.children.filter((c) => c !== id);
        this.regions.delete(id);
        this.#emit();
    }

    /**
     * Skapar en region från GeoJSON Polygon/MultiPolygon (koordinater [lon, lat]).
     * Skapar nya punkter; delar inga med kustdatan. Bara yttre ringar används.
     */
    addRegionFromGeometry({id, name, parent, minZoom = 0}, geometry) {
        this.#checkRegionParent(id, parent);
        if (!geometry || !['Polygon', 'MultiPolygon'].includes(geometry.type)) {
            throw new Error('Geometrin måste vara en GeoJSON Polygon eller MultiPolygon');
        }
        const polygons = geometry.type === 'Polygon' ? [geometry.coordinates] : geometry.coordinates;
        const coordinates = polygons.map((polygon) => {
            const ring = Array.isArray(polygon?.[0]) ? [...polygon[0]] : [];
            const first = ring[0];
            const last = ring[ring.length - 1];
            if (ring.length > 1 && first[0] === last[0] && first[1] === last[1]) ring.pop();
            if (ring.length < 3) throw new Error('En ring behöver minst 3 punkter');
            return ring;
        });
        const rings = coordinates.map((ring) => ring.map(([lon, lat]) => this.addPoint([lon, lat])));
        this.addRegion({id, name, parent, rings, minZoom});
    }

    /** [[minLon, minLat], [maxLon, maxLat]] för en region, eller null om den saknar ringar. */
    bounds(id) {
        const r = this.regions.get(id);
        if (!r || r.rings.length === 0) return null;
        let minLon = Infinity, minLat = Infinity, maxLon = -Infinity, maxLat = -Infinity;
        for (const ring of r.rings) {
            for (const pid of ring) {
                const [lon, lat] = this.points[pid];
                if (lon < minLon) minLon = lon;
                if (lon > maxLon) maxLon = lon;
                if (lat < minLat) minLat = lat;
                if (lat > maxLat) maxLat = lat;
            }
        }
        return [[minLon, minLat], [maxLon, maxLat]];
    }

    setRings(id, rings) {
        this.#checkRings(rings);
        const region = this.regions.get(id);
        if (!region) throw new Error(`Okänd region: ${id}`);
        region.rings = rings;
        this.#emit();
    }

    setMinZoom(id, minZoom) {
        const region = this.regions.get(id);
        if (!region) throw new Error(`Okänd region: ${id}`);
        region.minZoom = minZoom;
        this.#emit();
    }

    visibleRegions(zoom) {
        const visible = [];
        const visit = (id, isRoot = false) => {
            const region = this.regions.get(id);
            if (!isRoot && zoom < region.minZoom) return;
            visible.push(region);
            for (const childId of region.children) visit(childId);
        };
        visit(this.rootId, true);
        return visible;
    }
}