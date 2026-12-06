// The colour of the grid's marks. No GNOME imports: the theme editor shows the
// same.

// Unless chosen, the grid is whatever stands out from the background. base and
// text: [r, g, b]. art: an abstract wallpaper lies under the grid.
export function markColour({base, text, wallpaper = false, art = false}) {
    const light = 0.299 * base[0] + 0.587 * base[1] + 0.114 * base[2] > 0.55;
    // Over a wallpaper, or on a light base, a theme's light text will not do.
    if (!light && (wallpaper || art))
        return [1, 1, 1];
    return light && !wallpaper && !art ? [0, 0, 0] : text;
}
