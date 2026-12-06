// The settings window's last page: what this is and who made it.
import Adw from 'gi://Adw';
import Gtk from 'gi://Gtk';

const LINKS = {
    'The project': [['GitHub', 'github.com/Mrdoumhann/Lemnis',
        'https://github.com/Mrdoumhann/Lemnis']],
    'Follow me': [['Instagram', '@ermedmn', 'https://www.instagram.com/ermedmn/']],
};

// folder: the extension's own.
export function aboutPage(window, folder) {
    const page = new Adw.PreferencesPage({title: 'About', icon_name: 'lemnis-about-symbolic'});

    const top = new Adw.PreferencesGroup();
    const box = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 14});
    const logo = new Gtk.Picture({
        can_shrink: true, height_request: 112, alternative_text: 'Lemnis',
    });
    // The name in the logo is white, so a light window has a dark-lettered one.
    const style = Adw.StyleManager.get_default();
    const show = () => logo.set_filename(
        `${folder}/assets/${style.dark ? 'logo' : 'logo-light'}.png`);
    const watch = style.connect('notify::dark', show);
    window.connect('close-request', () => {
        style.disconnect(watch);
        return false;
    });
    show();
    box.append(new Adw.Clamp({child: logo, maximum_size: 390}));
    box.append(new Gtk.Label({label: 'Vibe coded with Claude', css_classes: ['dim-label']}));
    top.add(box);
    page.add(top);

    const people = new Adw.PreferencesGroup();
    const developer = new Adw.ActionRow({title: 'Developer', subtitle: 'Erme Duman'});
    people.add(developer);
    page.add(people);

    for (const [title, links] of Object.entries(LINKS)) {
        const group = new Adw.PreferencesGroup({title});
        for (const [name, shown, uri] of links) {
            const row = new Adw.ActionRow({title: name, subtitle: shown, activatable: true});
            row.add_suffix(new Gtk.Image({icon_name: 'lemnis-open-symbolic'}));
            row.connect('activated',
                () => new Gtk.UriLauncher({uri}).launch(window, null, null));
            group.add(row);
        }
        page.add(group);
    }
    return page;
}
