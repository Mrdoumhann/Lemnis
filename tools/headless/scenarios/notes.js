// Notes are kept apart from their widgets: a note written in is kept in a
// file; × takes its widget away and the note stays in the Notes list, from
// which it comes back as it was, as big, beside the list; removing the list keeps
// every note; only the list's bin deletes one, file and all. Note widgets of
// before, which held their text, become notes; a file that cannot be read is
// set aside, never written over.
import GLib from 'gi://GLib';

const folder = () => GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', 'notes']);
const fileOf = id => GLib.build_filenamev([folder(), `${id}.json`]);
const read = id => {
    try {
        return JSON.parse(new TextDecoder().decode(GLib.file_get_contents(fileOf(id))[1]));
    } catch {
        return null;
    }
};
const exists = path => GLib.file_test(path, GLib.FileTest.EXISTS);

export default async ({check, sleep, ext, mouse, disable, enable}) => {
    mouse.move(960, 540);
    let widgets = ext()._widgets;
    for (let i = 0; i < 50 && !widgets._notes.ready; i++)
        await sleep(100);
    widgets.add('notes', 200, 200);
    await sleep(500);
    const list = () => widgets._views.find(v => v.widget.kind === 'notes');
    check('the list of notes is there', !!list());
    check('there is one list only', !ext()._widgets.canAdd('notes'));

    // A new one from the list, written in.
    list().content._notes.create();
    await sleep(800);
    const view = widgets._views.find(v => v.widget.kind === 'note');
    check('+ makes a note, open beside the list', !!view && view.widget.x > list().widget.x);
    const id = view.note.id;
    view.content._text.set_text('Shopping\nmilk');
    await sleep(300);
    view.content._end();
    await sleep(1200);
    check(`it is kept in its own file (${JSON.stringify(read(id)?.text)})`, read(id)?.text === 'Shopping\nmilk');
    // Moved far away and made wider.
    view.widget.x += 6000;
    view.widget.width = 330;
    widgets.update();

    // × only closes it.
    widgets._closeView(view);
    await sleep(1200);
    check('× takes the widget away', !widgets._noteView(id));
    check('the note stays in the list', widgets._notes.list().some(n => n.id === id));
    check('and in its file', read(id)?.text === 'Shopping\nmilk');

    // Back from the list, as it was, as big, beside the list.
    list().content._notes.open(id);
    await sleep(800);
    const again = widgets._noteView(id);
    check('the list opens it again', !!again);
    check(`with its text (${JSON.stringify(again?.content._text.get_text())})`,
        again?.content._text.get_text() === 'Shopping\nmilk');
    const lw = list().widget;
    check(`beside the list, not where it was (${again?.widget.x},${again?.widget.y})`,
        Math.hypot(again.widget.x - lw.x, again.widget.y - lw.y) < 900);
    check(`as big as it was (${again?.widget.width})`, again?.widget.width === 330);
    list().content._notes.open(id);
    await sleep(500);
    check('opened twice, it is still one', widgets._views.filter(v => v.note?.id === id).length === 1);

    // Removing the list keeps every note.
    widgets._closeView(list());
    await sleep(1000);
    check('without the list the note is still there', !!widgets._noteView(id) && exists(fileOf(id)));

    // Lemnis stops and starts: the note and its widget come back.
    await disable();
    await sleep(500);
    await enable();
    await sleep(2000);
    widgets = ext()._widgets;
    check('after Lemnis starts again, the note is back with its text',
        widgets._noteView(id)?.content._text.get_text() === 'Shopping\nmilk');

    // The bin deletes it, file and all; pressed once, then the cards drawn
    // again, it still asks.
    widgets.add('notes', 200, 200);
    await sleep(500);
    {
        const content = widgets._views.find(v => v.widget.kind === 'notes').content;
        const binOf = () => content._cards.get_children().find(c => c.get_child()
            .get_child_at_index(1)?.text?.startsWith('Shopping'))?.get_child()
            .get_child_at_index(0).get_child_at_index(1);
        binOf().emit('clicked', 1);
        content._fill();
        check('drawn again, the bin still asks', binOf()?.has_style_class_name('gnome-canvas-notes-confirm'));
        content._stopConfirm();
        content._fill();
        binOf().emit('clicked', 1);
        await sleep(100);
        check('one press does not delete', widgets._notes.list().some(n => n.id === id));
        content._stopConfirm();
    }
    widgets._views.find(v => v.widget.kind === 'notes').content._notes.remove(id);
    await sleep(1000);
    check('deleted: its widget goes', !widgets._noteView(id));
    check('and its file', !exists(fileOf(id)));
    check('and it is not listed', !widgets._notes.list().some(n => n.id === id));

    // A note widget of before, which held its text, and a file that cannot be read.
    const settings = ext().getSettings();
    await disable();
    await sleep(500);
    settings.set_string('widgets-data', JSON.stringify([{id: 'note-old1', kind: 'note', x: 10, y: 20,
        width: 300, height: 200, pinned: false, onTop: false, text: 'From before', colour: 'theme:1'}]));
    GLib.file_set_contents(fileOf('note-broken'), '{not json');
    await enable();
    await sleep(2500);
    widgets = ext()._widgets;
    check(`a note widget of before becomes a note (${JSON.stringify(read('note-old1'))})`,
        read('note-old1')?.text === 'From before' && read('note-old1')?.colour === 'theme:1');
    const kept = JSON.parse(settings.get_string('widgets-data')).find(w => w.kind === 'note');
    check(`its widget now only points at it (${JSON.stringify(kept)})`,
        kept?.noteId === 'note-old1' && kept.text === undefined);
    check('and shows it', widgets._noteView('note-old1')?.content._text.get_text() === 'From before');
    check('a file that cannot be read is set aside, not written over',
        exists(`${fileOf('note-broken')}.unreadable`) && !exists(fileOf('note-broken')));
};
