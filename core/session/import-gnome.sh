#!/bin/bash
# Once, by hand: what was chosen in the GNOME extension for the screen's
# corners, for the size of new windows,
# the dock's shortcuts and the folders of apps, kept as Lemnis's. It only reads
# GNOME's settings. What is already
# chosen in Lemnis for these is replaced.
set -eu

schemas=$(echo "$HOME"/.local/share/gnome-shell/extensions/lemnis@*/schemas | cut -d' ' -f1)
[[ -d $schemas ]] || { echo "the extension is not here: $schemas" >&2; exit 1; }
file=${1:-${XDG_CONFIG_HOME:-$HOME/.config}/lemnis/settings}
mkdir -p "$(dirname "$file")"
touch "$file"

of() {
    local v
    v=$(gsettings --schemadir "$schemas" get org.gnome.shell.extensions.gnome-canvas "$1")
    v=${v#\'}
    printf '%s' "${v%\'}"
}

keep() {
    sed -i "/^$1 *=/d" "$file"
    echo "$1 = $2" >> "$file"
    echo "$1 = $2"
}

for corner in top-left top-right bottom-left bottom-right; do
    case $(of "hot-corner-$corner") in
        show-all) does=windows ;;
        reveal) does=reveal ;;
        previous-view) does=back ;;
        home) does=home ;;
        focused) does=centre ;;
        tidy) does=tidy ;;
        line-up) does=line-up ;;
        lock) does=lock ;;
        *) does=nothing ;;
    esac
    keep "corner-$corner" "$does"
done
# GNOME's Files and Settings give their places to Lemnis's own.
ours() {
    sed -e 's/\borg\.gnome\.Nautilus\b/lemnis-files/g' -e 's/\borg\.gnome\.Settings\b/lemnis-settings/g'
}

# The dock's own shortcuts, in their order; only apps have a place in Lemnis's.
apps=$(of dock-shortcuts-data | python3 -c '
import json, sys
print(", ".join(e["app"].removesuffix(".desktop") for e in json.load(sys.stdin) if e.get("app")))' 2>/dev/null | ours || true)
[[ $apps ]] && keep dock "$apps"
# A folder kept in the dock becomes a small app of its own that opens it.
links=$(of dock-shortcuts-data | python3 -c '
import json, os, sys, urllib.parse
data = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
ids = []
for i, e in enumerate(json.load(sys.stdin)):
    uri = e.get("uri", "")
    if e.get("app") or not uri.startswith(("file://", "trash:")):
        continue
    trash = uri.startswith("trash:")
    path = uri if trash else urllib.parse.unquote(uri[7:])
    name = e.get("name") or ("Trash" if trash else os.path.basename(path.rstrip("/"))) or path
    name = "".join(c for c in name if c.isprintable())
    # As a word of a desktop file: in quotes, those four marks escaped, and
    # the escapes escaped once more.
    word = path
    for mark in "\\\"`$":
        word = word.replace(mark, "\\" + mark)
    word = word.replace("\\", "\\\\").replace("%", "%%")
    icon = "user-trash" if trash else "folder"
    os.makedirs(os.path.join(data, "applications"), exist_ok=True)
    with open(os.path.join(data, "applications", "lemnis-folder-%d.desktop" % i), "w") as file:
        file.write("[Desktop Entry]\nType=Application\nName=%s\nExec=lemnis-own files \"%s\"\n"
                   "Icon=%s\nOnlyShowIn=Lemnis;\n" % (name, word, icon))
    ids.append("lemnis-folder-%d" % i)
print(", ".join(ids))')
[[ $links ]] && keep dock "${apps:+$apps, }$links"

# The folders of all apps, as "name: app, app | name: app".
folders=$(python3 -c '
from gi.repository import Gio
top = Gio.Settings.new("org.gnome.desktop.app-folders")
all = []
for child in top.get_strv("folder-children"):
    f = Gio.Settings.new_with_path("org.gnome.desktop.app-folders.folder", top.get_property("path") + "folders/" + child + "/")
    name = f.get_string("name").removesuffix(".directory").removeprefix("X-GNOME-") or child
    name = name.replace("|", " ").replace(":", " ")
    apps = [a.removesuffix(".desktop") for a in f.get_strv("apps")]
    if apps:
        all.append(name + ": " + ", ".join(apps))
print(" | ".join(all))' 2>/dev/null || true)
[[ $folders ]] && keep app-folders "$folders"

[[ $(of dock-perf) == true ]] && keep dock-perf yes
keep new-width "$(of default-width)"
keep new-height "$(of default-height)"
# {"app.desktop":{"width":"half","height":"full"}} as "app half full; ..."
keep size-rules "$(of size-rules | python3 -c '
import json, sys
rules = json.load(sys.stdin)
print("; ".join(f"{app.removesuffix(".desktop")} {r["width"]} {r["height"]}" for app, r in rules.items()))' | ours)"
