// A widget that holds the keyboard (a note being written in, the Notes
// search) is brought in front of the windows when pressed. It must let the
// keyboard go once done: else GNOME counts a grab that is gone and the
// canvas takes no wheel (zoom) or press after.
export default async ({check, sleep, ext, mouse, Main}) => {
    // The first move goes astray: two, away from the corners.
    mouse.move(960, 540);
    await sleep(200);
    mouse.move(961, 541);
    await sleep(300);
    const w = ext()._widgets;
    for (let i = 0; i < 50 && !w._notes.ready; i++)
        await sleep(100);
    const clickAt = async (actor, dx, dy) => {
        const [x, y] = actor.get_transformed_position();
        await mouse.click(x + dx, y + dy);
        await sleep(700);
    };
    const canvas = async () => {
        await mouse.click(1500, 950);
        await sleep(500);
    };
    w.add('notes', 300, 200);
    await sleep(600);
    const list = w._views.find(v => v.widget.kind === 'notes');
    const plus = list.bar.get_children().find(c => c.accessible_name === 'New note');
    for (let i = 0; i < 3; i++)
        await clickAt(plus, 8, 8);
    check('+ three times: three notes, the last being written in',
        w._views.filter(v => v.widget.kind === 'note').length === 3 && Main.modalCount === 1,
        `${Main.modalCount}`);
    await canvas();
    check('a click on the canvas lets the keyboard go', Main.modalCount === 0, `${Main.modalCount}`);

    await clickAt(list.content._search, 40, 10);
    check('searching, the list is in front of the windows',
        !!list.content._grab && list.frame.get_parent() === w._topLayer);
    await clickAt(list.content._cards.get_child_at_index(0), 60, 40);
    await canvas();
    check('after a card and a click elsewhere, nothing holds the keyboard', Main.modalCount === 0,
        `${Main.modalCount}`);

    const note = w._views.find(v => v.widget.kind === 'note');
    await clickAt(note.content.actor, 40, 60);
    await sleep(300);
    check('a note clicked into comes in front, still written in',
        note.content.writing && note.frame.get_parent() === w._topLayer &&
        global.stage.key_focus === note.content._text);
    await canvas();
    check('and lets the keyboard go after', Main.modalCount === 0, `${Main.modalCount}`);
};
