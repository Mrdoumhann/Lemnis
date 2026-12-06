// What the Applications tile shows: the system's logo, found as GNOME's own
// About page finds it (LOGO in /etc/os-release, from the icon theme), Lemnis's
// mark, or a picture of one's own. Whatever is missing falls back to Lemnis's.
import GLib from 'gi://GLib';

export const LEMNIS_MARK = 'assets/appIcon.png';

// The system's logo name, or ''.
export const systemLogo = () => GLib.get_os_info('LOGO') ?? '';

// has(name): whether the icon theme has it. Returns {name} or {path}.
export function appsIcon(choice, file, has, extensionPath) {
    if (choice === 'file' && file && GLib.file_test(file, GLib.FileTest.IS_REGULAR))
        return {path: file};
    const logo = systemLogo();
    if (choice === 'system' && logo && has(logo))
        return {name: logo};
    return {path: `${extensionPath}/${LEMNIS_MARK}`};
}
