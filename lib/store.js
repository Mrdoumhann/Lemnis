// JSON kept in a string setting.
export function loadJson(settings, key, fallback) {
    try {
        return JSON.parse(settings.get_string(key)) ?? fallback;
    } catch {
        return fallback;
    }
}

export function saveJson(settings, key, value) {
    const text = JSON.stringify(value);
    if (settings.get_string(key) !== text)
        settings.set_string(key, text);
}

export const isRect = r => !!r &&
    [r.x, r.y, r.width, r.height].every(Number.isFinite) && r.width > 0 && r.height > 0;
