// What the GNOME extension's own code answers, for golden.rs to compare with:
//   gjs -m core/canvas/tests/golden.js > core/canvas/tests/golden.json
import * as Geo from '../../../lib/geometry.js';
import {clusterSpot} from '../../../lib/cluster.js';

let seed = 7;
const random = (lo, hi) => {
    seed = (seed * 16807) % 2147483647;
    return lo + (hi - lo) * seed / 2147483647;
};
const whole = (lo, hi) => Math.round(random(lo, hi));
const rect = () => ({x: whole(-3000, 3000), y: whole(-3000, 3000),
    width: whole(200, 2000), height: whole(150, 1400)});
const camera = () => ({x: random(-5000, 5000), y: random(-5000, 5000), zoom: random(0.1, 1)});
const area = {x: 0, y: 32, width: 1920, height: 1048};

const cases = {area, cameras: [], places: []};
for (let i = 0; i < 100; i++) {
    const [a, b, r, t] = [camera(), camera(), rect(), random(0, 1)];
    const [sx, sy, zoom] = [random(0, 1920), random(0, 1080), random(0.05, 1.3)];
    cases.cameras.push({a, b, r, t, sx, sy, zoom,
        zoomed: Geo.zoomAt(a, sx, sy, zoom), panned: Geo.panByScreen(a, sx, sy),
        mixed: Geo.mixCamera(a, b, t, area), window: Geo.cameraForWindow(r, area, a.zoom),
        fit: Geo.fitCamera(r, area), share: Geo.visibleShare({...r, x: r.x / 3, y: r.y / 3}, area),
        snapped: Geo.snapCamera({...a, zoom: i % 2 ? 1.001 : a.zoom}),
        grid: Geo.gridSpacing(a.zoom)});
}
for (let i = 0; i < 200; i++) {
    // Placed one after the other, as windows are.
    const home = {x: random(-2000, 2000), y: random(-2000, 2000)};
    const gap = whole(0, 40);
    const occupied = [];
    for (let n = 0; n <= i % 9; n++) {
        const size = {width: whole(200, 1500), height: whole(150, 1000)};
        const near = occupied.length && n % 2 ? occupied[whole(0, occupied.length - 1)] : null;
        const spot = clusterSpot(occupied, size, home, near, gap);
        cases.places.push({occupied: [...occupied], size, home, near, gap, spot});
        occupied.push({...spot, ...size});
    }
}
print(JSON.stringify(cases));
