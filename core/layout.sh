# The keyboard layout of GNOME's settings, its first one, for Lemnis: "tr" or
# "us+dvorak" there. One already chosen (XKB_DEFAULT_LAYOUT) stays.
if [[ -z ${XKB_DEFAULT_LAYOUT:-} ]]; then
    source=$(gsettings get org.gnome.desktop.input-sources sources 2>/dev/null |
        sed -n "s/^[^(]*('xkb', '\([^']*\)').*/\1/p" || true)
    if [[ -n $source ]]; then
        export XKB_DEFAULT_LAYOUT=${source%%+*}
        [[ $source != *+* ]] || export XKB_DEFAULT_VARIANT=${source#*+}
    fi
fi
