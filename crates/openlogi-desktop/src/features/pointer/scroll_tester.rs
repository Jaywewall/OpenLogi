//! A dialog to try the wheels in: a long numbered page for the main wheel and
//! a timeline for the thumb wheel.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled, Window, div, prelude::FluentBuilder as _, px,
    relative, uniform_list,
};
use gpui_kit::component::{WindowExt as _, h_flex, v_flex};

use crate::ui::theme::{self, Palette, Typography as _};

const ROWS: usize = 1000;
const ROW_H: f32 = 28.;
const PAGE_H: f32 = 300.;
const BARS: u16 = 200;
const BAR_W: f32 = 120.;
const TIMELINE_H: f32 = 76.;
const DIALOG_W: f32 = 640.;

/// Open the scroll tester over `window`.
pub(super) fn open(window: &mut Window, cx: &mut App) {
    let scrolled = ScrollHandle::new();
    window.open_dialog(cx, move |dialog, _, cx| {
        let pal = theme::palette(cx);
        dialog
            .w(px(DIALOG_W))
            .title(tr!("pointer.scroll_test"))
            .child(
                v_flex()
                    .gap_4()
                    .child(area(tr!("pointer.scroll_test_main"), page(pal), pal))
                    .child(area(
                        tr!("pointer.scroll_test_thumb"),
                        timeline(&scrolled, pal),
                        pal,
                    )),
            )
    });
}

fn area(label: SharedString, content: impl IntoElement, pal: Palette) -> impl IntoElement {
    v_flex()
        .gap_2()
        .child(div().text_caption().text_color(pal.text_muted).child(label))
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .rounded(pal.control_radius)
                .border_1()
                .border_color(pal.border)
                .bg(pal.page)
                .child(content),
        )
}

/// Numbered lines, every tenth one marked so distance can be counted.
fn page(pal: Palette) -> impl IntoElement {
    let mut list = uniform_list("scroll-test-page", ROWS, move |rows, _, _| {
        rows.map(|row| {
            let tenth = (row + 1) % 10 == 0;
            h_flex()
                .h(px(ROW_H))
                .w_full()
                .px_3()
                .gap_3()
                .text_caption()
                .text_color(if tenth {
                    pal.text_primary
                } else {
                    pal.text_muted
                })
                .when(tenth, |line| line.bg(pal.control))
                .child(div().w(px(40.)).child((row + 1).to_string()))
                .child(
                    // Uneven lengths, so the eye has something to follow.
                    div()
                        .h(px(8.))
                        .w(relative([0.8, 0.55, 0.7, 0.35, 0.62, 0.48, 0.75][row % 7]))
                        .rounded_full()
                        .bg(pal.border),
                )
        })
        .collect()
    })
    .debug_selector(|| "scroll-test-page".into())
    .w_full()
    .h(px(PAGE_H));
    list.style().restrict_scroll_to_axis = Some(true);
    list
}

/// Numbered bars with four beats each, like an audio editor's timeline. Only
/// the bars in view are built, so a frame stays cheap.
fn timeline(scrolled: &ScrollHandle, pal: Palette) -> impl IntoElement {
    let offset = -scrolled.offset().x;
    let in_view = (0..BARS).filter(move |&bar| {
        let left = px(f32::from(bar) * BAR_W) - offset;
        left > px(-BAR_W) && left < px(DIALOG_W)
    });
    div()
        .id("scroll-test-timeline")
        .debug_selector(|| "scroll-test-timeline".into())
        .w_full()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(scrolled)
        .child(
            div()
                .relative()
                .w(px(f32::from(BARS) * BAR_W))
                .h(px(TIMELINE_H))
                .children(in_view.map(|bar| timeline_bar(bar, pal))),
        )
}

fn timeline_bar(bar: u16, pal: Palette) -> impl IntoElement {
    v_flex()
        .debug_selector(move || format!("scroll-test-bar-{bar}"))
        .absolute()
        .left(px(f32::from(bar) * BAR_W))
        .w(px(BAR_W))
        .h_full()
        .border_l_1()
        .border_color(pal.border)
        .child(
            div()
                .px_2()
                .py_1()
                .text_caption()
                .text_color(pal.text_muted)
                .child((bar + 1).to_string()),
        )
        .child(h_flex().flex_1().children((0..4).map(|beat| {
            div()
                .flex_1()
                .h_full()
                .border_l_1()
                .border_color(pal.border)
                .when((bar + beat).is_multiple_of(3), |cell| cell.bg(pal.control))
        })))
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, ScrollDelta, ScrollEvent, TestAppContext, point, size};

    use super::*;
    use crate::services::i18n::LOCALE_LOCK;

    struct Host(ScrollHandle);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let pal = theme::palette(cx);
            v_flex()
                .size_full()
                .child(page(pal))
                .child(timeline(&self.0, pal))
        }
    }

    /// Only the thumb wheel moves the timeline: a main-wheel turn over it
    /// must not pass for sideways scrolling.
    #[gpui::test]
    fn the_timeline_moves_only_sideways(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            theme::register_builtin_themes(cx);
        });
        let (_, cx) = cx.add_window_view(|_, _| Host(ScrollHandle::new()));
        cx.simulate_resize(size(px(640.), px(480.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let position = cx
            .debug_bounds("scroll-test-timeline")
            .expect("the timeline is drawn")
            .center();
        let mut left_after = |x: f32, y: f32| {
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(x), px(y))),
                ..Default::default()
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.debug_bounds("scroll-test-bar-3")
                .expect("the bar is drawn")
                .left()
        };
        let start = left_after(0., -200.);
        assert_eq!(start, px(3. * BAR_W), "the main wheel leaves it alone");
        assert_eq!(left_after(-200., 0.), start - px(200.));

        // Bars come into view as the timeline moves on, and leave it behind.
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(-5000.), px(0.))),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("scroll-test-bar-45").is_some());
        assert!(cx.debug_bounds("scroll-test-bar-3").is_none());
    }
}
