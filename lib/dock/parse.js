// Reading the numbers the performance card shows. No GNOME imports, so it can
// be tested with plain gjs.

// Busy and total time of all processors, from /proc/stat.
export function cpuTimes(text) {
    // user nice system idle iowait irq softirq steal
    const v = text.split('\n')[0].trim().split(/\s+/).slice(1, 9).map(Number);
    const total = v.reduce((a, b) => a + b, 0);
    return {busy: total - v[3] - v[4], total};
}

export function cpuShare(before, after) {
    const total = after.total - before.total;
    return total > 0 ? Math.min(Math.max((after.busy - before.busy) / total, 0), 1) : 0;
}

// Bytes, from /proc/meminfo.
export function memory(text) {
    const kb = key => Number(text.match(new RegExp(`^${key}:\\s+(\\d+)`, 'm'))?.[1] ?? 0);
    const total = kb('MemTotal') * 1024;
    return {total, used: total - kb('MemAvailable') * 1024};
}

// The interface of the default route with the lowest metric, from
// /proc/net/route.
export function defaultInterface(text) {
    let best = null;
    for (const line of text.split('\n').slice(1)) {
        const f = line.trim().split(/\s+/);
        if (f[1] === '00000000' && (!best || Number(f[6]) < best.metric))
            best = {name: f[0], metric: Number(f[6])};
    }
    return best?.name ?? null;
}

// Bytes received and sent by an interface, from /proc/net/dev.
export function traffic(text, name) {
    for (const line of text.split('\n')) {
        const [iface, rest] = line.split(':');
        if (rest !== undefined && iface.trim() === name) {
            const f = rest.trim().split(/\s+/).map(Number);
            return {received: f[0], sent: f[8]};
        }
    }
    return null;
}

// One line of nvidia-smi's CSV: index, name, load, memory used and total (MiB),
// temperature.
export function nvidiaLine(line) {
    const f = line.split(',').map(s => s.trim());
    if (f.length < 6)
        return null;
    const number = s => (Number.isFinite(Number(s)) ? Number(s) : null);
    return {
        index: f[0],
        name: f[1].replace(/^NVIDIA (GeForce )?/, ''),
        load: number(f[2]) === null ? null : number(f[2]) / 100,
        used: number(f[3]) === null ? null : number(f[3]) * 1024 ** 2,
        total: number(f[4]) === null ? null : number(f[4]) * 1024 ** 2,
        temperature: number(f[5]),
    };
}

export function formatBytes(bytes) {
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let i = 0;
    while (bytes >= 1000 && i < units.length - 1) {
        bytes /= 1024;
        i++;
    }
    return `${bytes < 10 && i > 0 ? bytes.toFixed(1) : Math.round(bytes)} ${units[i]}`;
}
