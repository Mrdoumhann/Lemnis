// The line around a new window fits it once it has opened: not GNOME's
// opening animation, nor the size it first had.
export default async ({check, sleep, ext, window}) => {
    const lemnis = ext();
    const ring = lemnis._ring;
    for (const [t, w, h] of [['Ring A', 900, 600], ['Ring B', 500, 350]]) {
        const win = await window(t, w, h);
        // Slow machines (software drawing) take a while to show it at all.
        for (let i = 0; i < 30 && !lemnis._canvas.entryFor(win); i++)
            await sleep(100);
        for (const wait of [500, 1500]) {
            await sleep(wait);
            const entry = lemnis._canvas.entryFor(win);
            const f = win.get_frame_rect();
            const s = entry.actor.scale_x;
            const bw = lemnis._settings.get_int('focus-ring-width');
            const want = [Math.round(f.width * s) + 2 * bw, Math.round(f.height * s) + 2 * bw];
            const got = [ring.actor.width, ring.actor.height];
            check(`${t} after ${wait}ms: ring ${got} for frame ${want} (focus ${global.display.focus_window === win}, visible ${ring.actor.visible})`,
                Math.abs(got[0] - want[0]) <= 1 && Math.abs(got[1] - want[1]) <= 1);
        }
    }
};
