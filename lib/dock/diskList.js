// The disks the dock can show, as GNOME's file manager lists them: the system
// disk, partitions, plugged-in devices and network shares. The preferences use
// this too, so there is nothing of GNOME Shell in it.
import Gio from 'gi://Gio';

// The same for a disk every time it is plugged in.
const volumeKey = volume => volume.get_uuid() ?? volume.get_identifier('uuid') ??
    volume.get_identifier('unix-device') ?? volume.get_name();

export function listDisks(monitor) {
    const places = [{
        key: 'system', name: 'System', icon: Gio.ThemedIcon.new('drive-harddisk-system'),
        uri: 'file:///', root: Gio.File.new_for_path('/'),
    }];
    for (const volume of monitor.get_volumes()) {
        const mount = volume.get_mount();
        const drive = volume.get_drive();
        places.push({
            key: volumeKey(volume),
            name: volume.get_name(), detail: drive?.get_name(), icon: volume.get_icon(),
            volume, mount, uri: mount?.get_root().get_uri(), root: mount?.get_root(),
            removable: !!drive?.is_removable(),
        });
    }
    // Network shares and the like, which have no volume.
    for (const mount of monitor.get_mounts()) {
        if (mount.get_volume() || mount.is_shadowed())
            continue;
        places.push({
            key: mount.get_root().get_uri(),
            name: mount.get_name(), icon: mount.get_icon(), mount,
            uri: mount.get_root().get_uri(), root: mount.get_root(),
        });
    }
    return places;
}
