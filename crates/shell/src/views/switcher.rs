//! Alt+Tab: every window, numbered, filtered by typing. As live pictures, as icons with the name of the chosen
//! one, or as a list next to one large picture.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::AltTab;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::wins::Win;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
/// Under the icons, for the name of the chosen window.
const NAME: f32 = 36.0;
/// Between the list and the picture.
const GAP: f32 = 12.0;

/// What a screen has to offer.
fn room(ctx: Ctx) -> (f32, f32) {
    (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD)
}

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = room(ctx);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // Allow a small reduction in tile width to avoid an unnecessarily tall grid.
    // E.g. nine windows on a 1920x1080 screen fit 5+4 almost as large as 3+3+3.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let w = tile(cols);
        let wide = cols as f32 * w / (rows as f32 * (w / 1.6 + HEAD));
        let empty = (cols * rows - n) as f32 / cols as f32;
        (wide / 2.6).ln().abs() + 0.75 * empty
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) >= most * 0.95).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    let w = tile(cols);
    (cols, w, w / 1.6 + HEAD)
}

/// Columns and size of a square for `n` icons. One row if it can be, all about as long if not, and smaller
/// squares only when there is no room for more rows.
fn icons(n: usize, ctx: Ctx) -> (usize, f32) {
    let n = n.max(1);
    let room = room(ctx);
    let rows = |side: f32| n.div_ceil(((room.0 / side) as usize).max(1));
    let side = (0..25).map(|i| 80.0 - 2.0 * i as f32).find(|s| rows(*s) as f32 * s + NAME <= room.1).unwrap_or(30.0);
    (n.div_ceil(rows(side)), side)
}

/// How many rows a list of `n` windows has, how big they are, and how big the picture next to them is.
fn list(n: usize, ctx: Ctx) -> (usize, (f32, f32), (f32, f32)) {
    let room = room(ctx);
    // Lower rows before a second column.
    let cols = n.div_ceil(((room.1 / 28.0) as usize).max(1)).max(1);
    let rows = n.div_ceil(cols).max(1);
    let row = ((room.0 * 0.56 / cols as f32).min(300.0), (room.1 / rows as f32).min(40.0));
    let w = (room.0 - cols as f32 * row.0 - GAP).min(ctx.w * 0.4).min(720.0).min((room.1 - HEAD) * 1.6);
    (rows, row, (w, w / 1.6 + HEAD))
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (w, h) = match st.cfg.general.alt_tab_shows {
        AltTab::Pictures => {
            let (cols, w, h) = grid(n, ctx);
            ((cols as f32 * w).max(228.0), n.div_ceil(cols) as f32 * h)
        }
        AltTab::Icons => {
            let (cols, side) = icons(n, ctx);
            ((cols as f32 * side).max(320.0), n.div_ceil(cols) as f32 * side + NAME)
        }
        AltTab::List => {
            let (rows, row, big) = list(n, ctx);
            (n.div_ceil(rows) as f32 * row.0 + GAP + big.0, (rows as f32 * row.1).max(big.1))
        }
    };
    (w + 2.0 * PAD, h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    match st.cfg.general.alt_tab_shows {
        AltTab::Pictures => draw_pictures(ui, a),
        AltTab::Icons => draw_icons(ui, a),
        AltTab::List => draw_list(ui, a),
    }
}

/// The windows in their order, each with its app and whether it is the chosen one.
fn windows(st: &State) -> impl Iterator<Item = (usize, &Win, IconRef, bool)> {
    st.switch.iter().enumerate().filter_map(|(i, hwnd)| {
        let win = st.wins.iter().find(|x| x.hwnd == *hwnd)?;
        Some((i, win, IconRef::App(st.owner.get(hwnd).cloned().unwrap_or_default()), i == st.selected))
    })
}
/// The place of a window. The one of the chosen window has the frame, which comes with the pointer too.
fn place(ui: &mut Ui, r: Rect, radius: f32, win: &Win, on: bool) {
    if on {
        ui.out.ring = Some((r, radius));
    }
    // Where pointing does not choose, it still has to show what a click would hit.
    let glow = ui.st.cfg.switcher.by_click.then_some(radius);
    let s = ui.spot(r, &win.title, radius, Act::Window(win.hwnd));
    s.role = Role::Radio(on);
    s.glow = glow;
}
/// The number that goes there at once. Only the first nine have one.
fn number(ui: &Ui, i: usize, r: Rect) {
    ui.center(&(i + 1).to_string(), r, 11.0, 600, ui.c.faint);
}
fn name(ui: &Ui, title: &str, r: Rect, size: f32, on: bool) {
    let c = ui.c;
    ui.text(title, r, size, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
}
fn live(ui: &mut Ui, win: &Win, icon: &IconRef, shot: Rect, size: f32) {
    if win.minimized {
        // The window manager keeps the last picture of it, which covers this. One that was never open has none.
        ui.picture(icon, shot.center(size, size));
    }
    ui.out.thumbs.push((win.hwnd, shot));
}

/// A button to close the window that is pointed at. It comes after all of them, which keep their numbers while the pointer goes from one
/// to the next.
fn shut(ui: &mut Ui, close: Option<(Rect, &Win)>) {
    if let Some((r, win)) = close {
        ui.icon_button(r.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), win.title), Act::CloseWindow(win.hwnd));
    }
}

fn draw_pictures(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    let mut close = None;
    for (i, win, icon, on) in windows(st) {
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0);
        place(ui, r, 16.0, win, on);
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&icon, t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if st.pointed == Some(win.hwnd) {
            close = Some((t.cut_right(24.0), win));
        } else if i < 9 {
            number(ui, i, t.cut_right(18.0));
        }
        name(ui, &win.title, t, 12.0, on);
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.plate(shot, 11.0, c.card);
        live(ui, win, &icon, shot, 48.0);
    }
    shut(ui, close);
}

fn draw_icons(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let mut under = a.cut_bottom(NAME);
    under.cut_top(8.0);
    let (cols, side) = icons(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * side / 2.0;
    let mut close = None;
    for (i, win, icon, on) in windows(st) {
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * side, a.y + y * side, side, side).inset(3.0, 3.0);
        place(ui, r, (side * 0.2).round(), win, on);
        let s = (side * 0.6).round();
        ui.picture(&icon, r.center(s, s));
        // Only next to icons of about the full size is there a corner for them.
        let corner = rect(r.right() - 19.0, r.y + 3.0, 15.0, 15.0);
        if side > 70.0 && st.pointed == Some(win.hwnd) {
            close = Some((corner, win));
        } else if i < 9 && side > 70.0 {
            number(ui, i, corner);
        }
        if on {
            ui.center(&win.title, under, 14.0, 600, ui.c.text);
        }
    }
    shut(ui, close);
}

fn draw_list(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let (rows, (w, h), big) = list(st.switch.len(), ui.ctx);
    let big = a.cut_right(big.0);
    ui.card(big);
    let mut close = None;
    for (i, win, icon, on) in windows(st) {
        let r = rect(a.x + (i / rows) as f32 * w, a.y + (i % rows) as f32 * h, w, h).inset(1.0, 1.5);
        place(ui, r, ROW_CORNER, win, on);
        let mut t = r.inset(9.0, 0.0);
        ui.picture(&icon, t.cut_left(20.0).center(20.0, 20.0));
        t.cut_left(9.0);
        if st.pointed == Some(win.hwnd) && !on {
            close = Some((t.cut_right(16.0), win));
        } else if i < 9 {
            number(ui, i, t.cut_right(16.0));
        }
        name(ui, &win.title, t, 13.0, on);
    }
    // After all of them, since the places are counted as the windows are.
    if let Some((_, win, icon, _)) = windows(st).find(|w| w.3) {
        ui.spot(big, &win.title, CORNER, Act::Window(win.hwnd)).glow = None;
        let mut head = rect(big.x + 14.0, big.y + 2.0, big.w - 18.0, 28.0);
        shut(ui, Some((head.cut_right(26.0), win)));
        name(ui, &win.title, head, 13.0, true);
        live(ui, win, &icon, rect(big.x + 8.0, big.y + HEAD, big.w - 16.0, big.h - HEAD - 8.0), 64.0);
    }
    shut(ui, close);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Draw the windows given as (window, app, minimized), and say which have a live picture.
    fn drawn(st: &mut State, windows: &[(isize, &str, bool)]) -> Vec<isize> {
        out(st, windows).thumbs.iter().map(|t| t.0).collect()
    }
    fn out(st: &mut State, windows: &[(isize, &str, bool)]) -> Out {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        for &(hwnd, id, minimized) in windows {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.owner.insert(hwnd, id.into());
            st.switch.push(hwnd);
        }
        let st = &*st;
        let ctx = Ctx { w: 1920.0, h: 1080.0, ..Default::default() };
        let (w, h) = size(st, ctx);
        let mut out = Out::default();
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, st, ctx, &What::Switcher);
                draw(&mut ui);
                out = ui.done();
            })
        })
        .unwrap();
        out
    }
    fn state() -> State {
        State::new(Default::default(), Default::default())
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        assert_eq!(drawn(&mut state(), &[(1, "", false), (2, "", true)]), [1, 2]);
    }
    #[test]
    fn the_window_under_the_pointer_can_be_closed() {
        let mut st = state();
        st.pointed = Some(1);
        let is = out(&mut st, &[(1, "", false), (2, "", false)]).spots.into_iter().map(|s| s.act).collect::<Vec<_>>();
        assert!(matches!(is[..], [Act::Window(1), Act::Window(2), Act::CloseWindow(1)]), "the windows keep their places");
    }
    #[test]
    fn a_chosen_icon_is_shown_here_too() {
        let mut st = state();
        st.cfg.bar.icons.insert("a".into(), r"C:\a.png".into());
        drawn(&mut st, &[(1, "a", false), (2, "b", false)]);
        let mut asked: Vec<String> = st.wanted.borrow_mut().drain().collect();
        asked.sort();
        assert_eq!(asked, [r"C:\a.png", "a", "b"], "its own one as well, until the chosen one is there");
    }

    const SCREENS: [(f32, f32); 5] = [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0), (2560.0, 720.0)];

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in SCREENS {
            let ctx = Ctx { w, h, ..Default::default() };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn any_number_of_icons_fits_the_screen() {
        for (w, h) in SCREENS {
            let ctx = Ctx { w, h, ..Default::default() };
            for n in 1..60 {
                let (cols, side) = icons(n, ctx);
                assert!(cols as f32 * side + 2.0 * PAD <= w * 0.86 && n.div_ceil(cols) as f32 * side + NAME + 2.0 * PAD <= h * 0.74, "{n} on {w}x{h}");
                assert!(side > 50.0, "{n} on {w}x{h}: {side}");
            }
        }
    }

    #[test]
    fn icons_stand_in_one_row_if_they_can() {
        let ctx = Ctx { w: 1920.0, h: 1080.0, ..Default::default() };
        assert_eq!([1, 7, 20, 21, 45].map(|n| icons(n, ctx)), [(1, 80.0), (7, 80.0), (20, 80.0), (11, 80.0), (15, 80.0)]);
    }

    #[test]
    fn a_list_and_its_picture_fit_the_screen() {
        for (w, h) in SCREENS {
            let ctx = Ctx { w, h, ..Default::default() };
            for n in 1..60 {
                let (rows, row, big) = list(n, ctx);
                let cols = n.div_ceil(rows);
                assert!(cols as f32 * row.0 + GAP + big.0 + 2.0 * PAD <= w * 0.86 + 0.1, "{n} on {w}x{h}");
                assert!((rows as f32 * row.1).max(big.1) + 2.0 * PAD <= h * 0.74 + 0.1, "{n} on {w}x{h}");
                assert!(row.0 > 120.0 && row.1 >= 28.0 && big.0 > 300.0, "{n} on {w}x{h}: {row:?} {big:?}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn nine_windows_use_two_centered_rows_on_landscape_screens() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let ctx = Ctx { w, h, ..Default::default() };
            assert_eq!(grid(8, ctx).0, 4);
            let (cols, tw, th) = grid(9, ctx);
            assert_eq!(cols, 5);
            assert_eq!(cell(5, 9, cols), (0.5, 1.0));
            assert_eq!(cell(8, 9, cols), (3.5, 1.0));
            assert!(cols as f32 * tw + 2.0 * PAD <= w * 0.86 + 0.01);
            assert!(2.0 * th + 2.0 * PAD <= h * 0.74 + 0.01);
            assert_eq!(grid(10, ctx).0, 5);
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { w: 1920.0, h: 1080.0, ..Default::default() };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 5));
    }
}
