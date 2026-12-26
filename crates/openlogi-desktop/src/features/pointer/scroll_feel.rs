//! The selected mouse's own scroll feel: the switch between it and OpenLogi's
//! scroll settings, and its speed controls.

use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, prelude::FluentBuilder as _,
};
use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _, h_flex, slider::Slider, v_flex,
};
use openlogi_core::config::ScrollCurve;

use super::scroll_tester;
use crate::state::{AppState, StateEvent};
use crate::ui::commit_slider::{CommitSlider, SliderRange};
use crate::ui::slider_row::SliderRow;
use crate::ui::theme::{self, SelectableStyle as _, Typography as _};

/// Percentage points one slider step moves.
const STEP: f32 = 5.;

pub struct ScrollFeelPanel {
    speed: CommitSlider<u8>,
    gentle: CommitSlider<u8>,
    thumb_speed: CommitSlider<u8>,
    _state_obs: Subscription,
}

impl ScrollFeelPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let speed = SliderRange::new(ScrollCurve::SPEED_MIN, ScrollCurve::SPEED_MAX);
        let gentle = SliderRange::new(0, ScrollCurve::GENTLE_MAX);
        Self {
            speed: slider(speed, cx, |curve, value| curve.speed = value),
            gentle: slider(gentle, cx, |curve, value| curve.gentle = value),
            thumb_speed: slider(speed, cx, |curve, value| curve.thumb_speed = value),
            _state_obs: AppState::repaint_on(cx, |event| {
                matches!(event, StateEvent::DeviceConfigChanged(_))
            }),
        }
    }
}

fn slider(
    range: SliderRange<u8>,
    cx: &mut Context<ScrollFeelPanel>,
    set: impl Fn(&mut ScrollCurve, u8) + 'static,
) -> CommitSlider<u8> {
    CommitSlider::new(range.step(STEP), 100, cx, move |_, value, cx| {
        AppState::apply(cx, |state| {
            let mut curve = state.current_wheel_curve();
            set(&mut curve, value);
            state.commit_wheel_curve(curve)
        });
    })
}

/// One slider's row, following `committed`, with 100 marked as the default.
fn row(
    slider: &CommitSlider<u8>,
    committed: u8,
    title: SharedString,
    description: SharedString,
    window: &mut Window,
    cx: &mut Context<ScrollFeelPanel>,
) -> SliderRow {
    slider.sync(committed, window, cx);
    let shown = slider.shown(committed);
    SliderRow::new(title, Slider::new(slider.slider()).horizontal())
        .value(format!("{shown}%"), ["250%"])
        .when(shown == 100, |row| row.marker(tr!("common.default")))
        .description(description)
}

impl Render for ScrollFeelPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = theme::palette(cx);
        let state = AppState::try_read(cx);
        let curve = state.map_or_else(ScrollCurve::default, AppState::current_wheel_curve);
        let supported = state.is_some_and(AppState::current_hires_wheel_supported);
        let mine = supported && curve.enabled;
        let choice = ButtonGroup::new("scroll-feel")
            .w_full()
            .outline()
            .disabled(!supported)
            .child(
                Button::new("scroll-feel-mine")
                    .debug_selector(|| "scroll-feel-mine".into())
                    .flex_1()
                    .label(tr!("pointer.scroll_feel_mine"))
                    .selected(mine)
                    .selected_segment(mine, cx),
            )
            .child(
                Button::new("scroll-feel-openlogi")
                    .debug_selector(|| "scroll-feel-openlogi".into())
                    .flex_1()
                    .label(tr!("pointer.onboard_openlogi"))
                    .selected(!mine)
                    .selected_segment(supported && !mine, cx),
            )
            .on_click(|indices, _, cx| {
                let enabled = indices.first() == Some(&0);
                AppState::apply(cx, |state| {
                    let curve = state.current_wheel_curve();
                    state.commit_wheel_curve(ScrollCurve { enabled, ..curve })
                });
            });
        let caption = if !supported {
            tr!("pointer.smooth_wheel_unsupported")
        } else if mine {
            tr!("pointer.scroll_feel_mine_description")
        } else {
            tr!("pointer.scroll_feel_openlogi_description")
        };
        let body = v_flex().w_full().gap_4().child(
            v_flex().gap_2().child(choice).child(
                gpui::div()
                    .text_caption()
                    .text_color(pal.text_muted)
                    .child(caption),
            ),
        );
        let test = Button::new("scroll-test")
            .outline()
            .small()
            .label(tr!("pointer.scroll_test"))
            .on_click(|_, window, cx| scroll_tester::open(window, cx));
        if !mine {
            return body.child(h_flex().child(test));
        }
        let fitted = ScrollCurve::default();
        body.child(row(
            &self.speed,
            curve.speed,
            tr!("pointer.scroll_feel_speed"),
            tr!("pointer.scroll_feel_speed_description"),
            window,
            cx,
        ))
        .child(row(
            &self.gentle,
            curve.gentle,
            tr!("pointer.scroll_feel_gentle"),
            tr!("pointer.scroll_feel_gentle_description"),
            window,
            cx,
        ))
        .child(row(
            &self.thumb_speed,
            curve.thumb_speed,
            tr!("pointer.scroll_feel_thumb"),
            tr!("pointer.scroll_feel_thumb_description"),
            window,
            cx,
        ))
        .child(
            h_flex().gap_2().child(test).child(
                Button::new("scroll-feel-reset")
                    .outline()
                    .small()
                    .label(tr!("pointer.momentum_reset"))
                    .disabled(curve == fitted)
                    .on_click(move |_, _, cx| {
                        AppState::apply(cx, |state| state.commit_wheel_curve(fitted));
                    }),
            ),
        )
    }
}
