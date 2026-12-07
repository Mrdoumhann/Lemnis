// A note is written in with keys and its bottom bar: new lines, lists made
// from the menu that go on, boxes to tick, indents, bold without marks in the
// text, undo and redo, the text's size; a click ticks a box.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, mouse, shot, Main}) => {
    mouse.move(960, 540);
    const widgets = ext()._widgets;
    for (let i = 0; i < 50 && !widgets._notes.ready; i++)
        await sleep(100);
    widgets.add('note', 400, 300);
    await sleep(800);
    const view = widgets._views.find(v => v.widget.kind === 'note');
    const note = view.content;
    const seat = global.stage.context.get_backend().get_default_seat();
    const keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    const now = () => GLib.get_monotonic_time();
    const press = (sym, state) => keyboard.notify_keyval(now(), sym, state);
    const key = async (sym, ...held) => {
        held.forEach(m => press(m, Clutter.KeyState.PRESSED));
        press(sym, Clutter.KeyState.PRESSED);
        press(sym, Clutter.KeyState.RELEASED);
        held.reverse().forEach(m => press(m, Clutter.KeyState.RELEASED));
        await sleep(60);
    };
    const type = async text => {
        for (const c of text)
            await key(c === '\n' ? Clutter.KEY_Return : Clutter.unicode_to_keysym(c.codePointAt(0)));
    };
    const ctrl = Clutter.KEY_Control_L;
    const shift = Clutter.KEY_Shift_L;
    const text = () => note._text.get_text();
    const styled = () => note._text.get_attributes()?.get_attributes?.().length ?? 0;
    const restart = async () => {
        note._text.set_text('');
        note._placeCursor();
        await sleep(100);
    };

    note.edit();
    await sleep(300);
    await type('a\nb');
    await key(Clutter.KEY_Return, shift);
    await type('c');
    check('Enter and Shift+Enter make new lines', text() === 'a\nb\nc', JSON.stringify(text()));

    // Lists come from the menu, not from what is typed.
    await restart();
    await type('- one');
    check('"- " stays as typed', text() === '- one', JSON.stringify(text()));
    await restart();
    await type('one\ntwo');
    note._text.set_selection(0, -1);
    note._format('bullet');
    await sleep(100);
    note._text.set_selection(99, 99);
    await type('\nthree\n\nafter');
    check('lines made a list go on, and an empty item ends it',
        text() === '• one\n• two\n• three\nafter', JSON.stringify(text()));

    await restart();
    await type('one');
    note._format('number');
    await sleep(100);
    await type('\ntwo');
    check('a numbered list counts', text() === '1. one\n2. two', JSON.stringify(text()));

    await restart();
    await type('milk');
    note._format('box');
    await sleep(100);
    await type('\neggs');
    await key(Clutter.KEY_Return, ctrl);
    check('boxes go on, Ctrl+Enter ticks one', text() === '☐ milk\n☑ eggs', JSON.stringify(text()));

    await key(Clutter.KEY_Tab);
    check('Tab moves the line in', text() === '☐ milk\n    ☑ eggs', JSON.stringify(text()));
    await key(Clutter.KEY_ISO_Left_Tab, shift);
    check('Shift+Tab back', text() === '☐ milk\n☑ eggs', JSON.stringify(text()));

    await restart();
    await type('make it bold');
    note._text.set_selection(8, 12);
    await key(Clutter.KEY_b, ctrl);
    await sleep(100);
    check('Ctrl+B adds no marks', text() === 'make it bold', JSON.stringify(text()));
    check('but makes it bold', JSON.stringify(note._spans) === '[[8,12,"bold"]]', JSON.stringify(note._spans));
    check('its button lit', note._toolButtons.bold.has_style_pseudo_class('checked'));
    note._text.set_selection(12, 12);
    await type(' too');
    check('what is typed after it is bold too', JSON.stringify(note._spans) === '[[8,16,"bold"]]',
        JSON.stringify(note._spans));
    await key(Clutter.KEY_b, ctrl);
    await type(' not');
    check('until bold is turned off', JSON.stringify(note._spans) === '[[8,16,"bold"]]',
        JSON.stringify(note._spans));
    await key(Clutter.KEY_z, ctrl);
    await key(Clutter.KEY_z, ctrl);
    check('Ctrl+Z goes back', text() === 'make it bold too' || text() === 'make it bold',
        JSON.stringify(text()));
    while (note._history.canUndo && text() !== 'make it bold')
        await key(Clutter.KEY_z, ctrl);
    await key(Clutter.KEY_z, ctrl);
    check('bold undone too', text() === 'make it bold' && note._spans.length === 0,
        `${JSON.stringify(text())} ${JSON.stringify(note._spans)}`);
    await key(Clutter.KEY_y, ctrl);
    check('and redone', JSON.stringify(note._spans) === '[[8,12,"bold"]]', JSON.stringify(note._spans));

    // The buttons in its bottom bar.
    check('its bottom bar shows while writing', note._tools.visible && note._tools.mapped);
    note._text.set_selection(0, 4);
    note._toolButtons.italic.emit('clicked', Clutter.BUTTON_PRIMARY);
    await sleep(100);
    check('Italic from the bar', note._spans.some(s => s[2] === 'italic' && s[0] === 0 && s[1] === 4),
        JSON.stringify(note._spans));
    note._toolButtons.heading.emit('clicked', Clutter.BUTTON_PRIMARY);
    await sleep(100);
    check('Heading makes the whole line one', note._spans.some(s => s[2] === 'heading' && s[0] === 0 &&
        s[1] === text().length), JSON.stringify(note._spans));
    note._toolButtons.heading.emit('clicked', Clutter.BUTTON_PRIMARY);
    await sleep(100);

    await key(Clutter.KEY_equal, ctrl);
    await key(Clutter.KEY_equal, ctrl);
    check('Ctrl++ makes the text bigger', view.note.textSize === 19, `${view.note.textSize}`);
    await key(Clutter.KEY_0, ctrl);
    check('Ctrl+0 back as it was', view.note.textSize === undefined, `${view.note.textSize}`);
    note._toolButtons.smaller.emit('clicked', Clutter.BUTTON_PRIMARY);

    await restart();
    note._format('heading');
    await type('shopping\n');
    note._format('box');
    await sleep(100);
    await type('milk\nbread ');
    note._format('italic');
    await type('fresh');
    note._format('italic');
    await type('\n\n');
    note._format('strike');
    await type('old');
    note._format('strike');
    await type(' https://example.org ');
    note._format('bold');
    await type('bold');
    await sleep(200);
    check('no marks in the text', text() === 'shopping\n☐ milk\n☐ bread fresh\nold https://example.org bold',
        JSON.stringify(text()));
    check('the heading is only its line', JSON.stringify(note._spans.find(s => s[2] === 'heading')) ===
        '[0,8,"heading"]', JSON.stringify(note._spans));
    check('its look is shown while writing', styled() > 5, `${styled()} attributes`);
    await shot('note-writing');
    await key(Clutter.KEY_Escape);
    await sleep(300);
    check('Escape stops writing', !note.writing);
    // The box on the second line, clicked from outside.
    const at = note._text.get_text().indexOf('☐');
    const [, x, y, height] = note._text.position_to_coords(at);
    const [sx, sy] = note._text.get_transformed_position();
    await mouse.click(sx + x + height / 3, sy + y + height / 2);
    await sleep(300);
    check('a click ticks a box', text().includes('☑ milk'), JSON.stringify(text()));
    check('without starting to write', !note.writing);
    await sleep(1500);
    const notePath = GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', 'notes',
        `${view.note.id}.json`]);
    const saved = JSON.parse(new TextDecoder().decode(GLib.file_get_contents(notePath)[1]));
    check('it is kept, with how it looks', saved?.text === text() && saved?.textSize === 13 &&
        JSON.stringify(saved?.spans) === JSON.stringify(note._spans),
        `${JSON.stringify(saved?.text)} ${saved?.textSize} ${JSON.stringify(saved?.spans)}`);
    await shot('note');

    // A right click, as a person makes it.
    const pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    mouse.move(sx + 60, sy + 20);
    await sleep(200);
    pointer.notify_button(now(), Clutter.BUTTON_SECONDARY, Clutter.ButtonState.PRESSED);
    pointer.notify_button(now(), Clutter.BUTTON_SECONDARY, Clutter.ButtonState.RELEASED);
    await sleep(400);
    const labels = note._menu._getMenuItems().map(i => i.label?.text);
    check('its menu has undo and lists', labels.includes('Undo') &&
        labels.includes('Convert to bulleted list') && !labels.includes('Format'), labels.join(', '));
    check('its look is kept after its style changes', styled() > 5, `${styled()} attributes`);
    await shot('note-menu');
    note._menu.close(false);
    await sleep(200);
    note._end();
    await sleep(300);

    // A click on the empty sheet, below the text, writes at its end.
    const [nx, ny] = note.actor.get_transformed_position();
    const [nw, nh] = note.actor.get_transformed_size();
    mouse.move(nx + nw / 2, ny + nh - 50);
    await sleep(200);
    await mouse.click(nx + nw / 2, ny + nh - 50);
    await sleep(300);
    check('a click on the empty sheet starts writing', note.writing);
    const before = text();
    await type('z');
    check('at the end of the text', text() === `${before}z`, JSON.stringify(text().slice(-5)));
    check('its bar shows while writing', view.bar.opacity > 0, `${view.bar.opacity}`);

    // While writing, its bar moves it at once.
    const [bx, by] = view.bar.get_transformed_position();
    const from = {x: view.widget.x, y: view.widget.y};
    mouse.move(bx + 20, by + 12);
    await sleep(200);
    mouse.down();
    await sleep(100);
    for (let i = 1; i <= 10; i++) {
        mouse.move(bx + 20 + i * 10, by + 12 + i * 5);
        await sleep(30);
    }
    mouse.up();
    await sleep(300);
    check('one press on its bar stops writing and moves it',
        !note.writing && view.widget.x - from.x > 50 && view.widget.y - from.y > 25,
        `${view.widget.x - from.x},${view.widget.y - from.y}`);

    // From one note straight to another.
    widgets.add('note', 900, 300);
    await sleep(800);
    const other = widgets._views.filter(v => v.widget.kind === 'note')[1].content;
    note.edit();
    await sleep(300);
    const [ox, oy] = other.actor.get_transformed_position();
    await mouse.click(ox + 100, oy + 120);
    await sleep(300);
    check('a click on another note writes there', !note.writing && other.writing,
        `${note.writing} ${other.writing}`);
    await type('q');
    check('and what is typed goes there', other._text.get_text() === 'q', JSON.stringify(other._text.get_text()));
    other._end();
};
