//! Alt+Tab: a strip of live pictures next to the bar, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Edge;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 12.0;
/// The line with the search and the keys, and its distance from the windows.
const FOOT: f32 = 26.0;
const GAP: f32 = 8.0;
/// Around a tile, inside it, and what stands under its picture.
const AROUND: f32 = 4.0;
const INSIDE: f32 = 6.0;
const NAME: f32 = 38.0;
/// A tile is no wider than this, and another row is better than one narrower than that.
const WIDE: f32 = 244.0;
const NARROW: f32 = 160.0;
/// Room for the search and the keys, however few windows there are.
const LEAST: f32 = 560.0;

/// How tall a tile is with a picture of 16:10.
fn tall(w: f32) -> f32 {
    (w - 2.0 * (AROUND + INSIDE)) / 1.6 + 2.0 * AROUND + INSIDE + NAME
}

/// Columns and tile size for `n` windows on this screen: one row while the names can be read, then more.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD - FOOT - GAP);
    for rows in 1..=n {
        let cols = n.div_ceil(rows);
        let w = (room.0 / cols as f32).min(WIDE);
        // The last rows may be empty when they are shared out.
        let h = n.div_ceil(cols) as f32 * tall(w);
        if h > room.1 {
            break;
        }
        if w >= NARROW {
            return (cols, w, tall(w));
        }
    }
    // Very many: as big as possible while everything fits.
    let flat = tall(0.0);
    let tile = |cols: usize| (room.0 / cols as f32).min((room.1 / n.div_ceil(cols) as f32 - flat) * 1.6).min(WIDE);
    let cols = (1..=n).max_by(|a, b| tile(*a).total_cmp(&tile(*b))).unwrap_or(1);
    (cols, tile(cols), tall(tile(cols)))
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let least = LEAST.min(ctx.w - 24.0);
    let frame = 2.0 * PAD + FOOT + GAP;
    if n == 0 {
        return (least, 110.0 + frame);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(least), n.div_ceil(cols) as f32 * h + frame)
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    // On the side of the bar, which stays where it is while the filter changes the number of rows.
    let line = if st.cfg.bar.edge == Edge::Bottom {
        let line = a.cut_bottom(FOOT);
        a.cut_bottom(GAP);
        line
    } else {
        let line = a.cut_top(FOOT);
        a.cut_top(GAP);
        line
    };
    let typed = !st.draft(Field::Filter).is_empty();
    if st.switch.is_empty() {
        ui.empty(a, g::WINDOW, tr("No windows"), if typed { tr("Nothing matches") } else { "" });
        return search(ui, line, typed);
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    let mut close = None;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(AROUND, AROUND);
        let on = i == st.selected;
        // Digits belong to the filter once there is one.
        let corner = tile(ui, win, r, on, (i < 9 && !typed).then_some(i + 1));
        if on {
            close = Some((corner, win));
        }
    }
    // After all windows, so that they are the first spots, in their order.
    if let Some((r, win)) = close {
        ui.icon_button(r, g::CLOSE, &format!("{} {}", tr("Close"), win.title), Act::CloseWindow(win.hwnd));
    }
    search(ui, line, typed);
}

/// One window. Returns the corner for its number, where the chosen one has a button instead: nothing of ours
/// can lie over a live picture.
fn tile(ui: &mut Ui, win: &smooth_platform::wins::Win, r: Rect, on: bool, number: Option<usize>) -> Rect {
    let (st, c) = (ui.st, ui.c);
    let id = st.owner.get(&win.hwnd).cloned().unwrap_or_default();
    if on {
        ui.p.fill(r, 16.0, c.card);
        ui.out.ring = Some((r, 16.0));
        ui.out.lit = Some(win.hwnd);
    }
    let s = ui.spot(r, &win.title, 16.0, Act::Window(win.hwnd));
    s.role = Role::Radio(on);
    s.glow = None;

    let mut a = r.inset(INSIDE, 0.0);
    a.cut_top(INSIDE);
    let mut name = a.cut_bottom(NAME);
    ui.p.fill(a, 11.0, c.card);
    // Of a minimized window the window manager keeps the last picture. Nothing goes below it: a dimmed one lets it through.
    ui.out.thumbs.push((win.hwnd, a));

    name.cut_left(3.0);
    ui.picture(&IconRef::App(id.clone()), name.cut_left(18.0).center(18.0, 18.0));
    name.cut_left(8.0);
    let corner = name.cut_right(22.0).center(22.0, 22.0);
    name.cut_right(4.0);
    if let Some(n) = number.filter(|_| !on) {
        let key = corner.center(18.0, 18.0);
        ui.p.fill(key, 6.0, c.track);
        ui.center(&n.to_string(), key, 11.0, 600, c.dim);
    }
    ui.text(&win.title, rect(name.x, name.y + 3.0, name.w, 17.0), 12.0, 600, if on { c.text } else { c.dim });
    let app = st.app_name(&id);
    let sub = if win.minimized { format!("{app} · {}", tr("minimized")) } else { app };
    ui.text(&sub, rect(name.x, name.y + 19.0, name.w, 15.0), 11.0, 400, if on { c.dim } else { c.faint });
    corner
}

/// What was typed, and the keys that do something, as many as there is room for.
fn search(ui: &mut Ui, mut a: Rect, typed: bool) {
    let c = ui.c;
    a = a.inset(6.0, 0.0);
    let mut keys = vec![("Tab", tr("Choose")), ("1 – 9", tr("Jump")), ("Del", tr("Close")), ("Esc", tr("Cancel"))];
    if typed {
        keys.remove(1);
    }
    let hint = tr("Type to find a window");
    let least = ui.p.measure(hint, 13.0, 400) + 40.0;
    let wide = |ui: &Ui, k: &(&str, &str)| (ui.p.measure(k.0, 11.0, 600) + 12.0, ui.p.measure(k.1, 11.5, 400) + 4.0);
    for k in keys.iter().rev() {
        let (key, what) = wide(ui, k);
        if a.w - (key + 6.0 + what + 10.0) < least {
            break;
        }
        ui.text(k.1, a.cut_right(what), 11.5, 400, c.faint);
        a.cut_right(6.0);
        let r = a.cut_right(key).center(key, 20.0);
        ui.p.fill(r, 6.0, c.track);
        ui.center(k.0, r, 11.0, 600, c.dim);
        a.cut_right(10.0);
    }
    ui.p.icon(g::SEARCH, a.cut_left(18.0), 13.0, c.dim);
    a.cut_left(8.0);
    ui.edit(a, Field::Filter, hint, 13.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shown(list: &[isize]) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for hwnd in list {
            st.wins.push(smooth_platform::wins::Win { hwnd: *hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: hwnd % 2 == 0, monitor: 0 });
            st.switch.push(*hwnd);
        }
        st
    }
    fn drawn(st: &State) -> Out {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(st, ctx);
        let mut out = Out::default();
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui);
                out = ui.out;
            })
        })
        .unwrap();
        out
    }

    #[test]
    fn minimized_windows_have_a_picture_too() {
        let out = drawn(&shown(&[1, 2]));
        assert_eq!(out.thumbs.iter().map(|t| t.0).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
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
    fn one_row_until_the_names_get_too_short() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        for n in 1..=10 {
            assert_eq!(grid(n, ctx).0, n);
        }
        assert_eq!(grid(3, ctx).1, WIDE);
        assert_eq!(grid(11, ctx).0, 6);
        assert!(grid(24, ctx).1 >= NARROW);
    }

    #[test]
    fn the_windows_come_before_the_button_that_closes_one() {
        let mut st = shown(&[1, 2, 3]);
        for (selected, edge) in [(0, Edge::Bottom), (2, Edge::Top)] {
            (st.selected, st.cfg.bar.edge) = (selected, edge);
            let out = drawn(&st);
            let acts: Vec<_> = out
                .spots
                .iter()
                .map(|s| match s.act {
                    Act::Window(h) => h,
                    Act::CloseWindow(h) => -h,
                    _ => 0,
                })
                .collect();
            assert_eq!(acts, [1, 2, 3, -(selected as isize + 1)]);
            assert_eq!(out.lit, Some(selected as isize + 1));
        }
    }
}
