// A picture's size from the first bytes of its file, without opening it:
// GdkPixbuf opens a picture whole even to say how big it is, and one too big
// for memory ends the Shell. PNG, JPEG, GIF, WebP and BMP; null for others,
// or for a file that is not what it says. {width, height, kind}: kind is
// 'jpeg' or 'other'.

// Enough for a JPEG's size after its camera's notes.
export const HEAD_BYTES = 256 * 1024;

const ascii = (data, at, text) => [...text].every((c, i) => data[at + i] === c.charCodeAt(0));

export function pictureSize(data) {
    if (!data || data.length < 26)
        return null;
    const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
    let kind = 'other';
    const size = (width, height) => (width > 0 && height > 0 ? {width, height, kind} : null);
    // PNG: its first chunk, IHDR.
    if (data[0] === 0x89 && ascii(data, 1, 'PNG') && ascii(data, 12, 'IHDR'))
        return size(view.getUint32(16), view.getUint32(20));
    if (ascii(data, 0, 'GIF8'))
        return size(view.getUint16(6, true), view.getUint16(8, true));
    if (ascii(data, 0, 'BM'))
        return size(Math.abs(view.getInt32(18, true)), Math.abs(view.getInt32(22, true)));
    if (ascii(data, 0, 'RIFF') && ascii(data, 8, 'WEBP') && data.length >= 30) {
        if (ascii(data, 12, 'VP8X'))
            return size(1 + (data[24] | data[25] << 8 | data[26] << 16),
                1 + (data[27] | data[28] << 8 | data[29] << 16));
        if (ascii(data, 12, 'VP8L') && data[20] === 0x2f) {
            const bits = view.getUint32(21, true);
            return size((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1);
        }
        if (ascii(data, 12, 'VP8 '))
            return size(view.getUint16(26, true) & 0x3fff, view.getUint16(28, true) & 0x3fff);
        return null;
    }
    // JPEG: the frame's header, past the others.
    if (data[0] === 0xff && data[1] === 0xd8) {
        kind = 'jpeg';
        let at = 2;
        while (at + 9 < data.length) {
            if (data[at] !== 0xff)
                return null;
            const marker = data[at + 1];
            if (marker === 0xff) {
                at++;
                continue;
            }
            if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker))
                return size(view.getUint16(at + 7), view.getUint16(at + 5));
            if (marker === 0xd9 || marker === 0xda)
                return null;
            at += 2 + view.getUint16(at + 2);
        }
    }
    return null;
}
