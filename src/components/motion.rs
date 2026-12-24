use std::time::Duration;

use gpui::{
    Animation, AnimationElement, AnimationExt, AnimationPhase, App, ElementId, IntoElement, Pixels,
    SpringAnimation, SpringConfig, Styled, ease_out_quint, px,
};

use super::{Icon, IconName};

/// Critically damped, so nothing overshoots. Settles in about 200 ms.
const SPRING: SpringConfig = SpringConfig::new(900., 60., 1.);
const ENTER: Duration = Duration::from_millis(180);

/// Moves between off and on. A new element starts settled, so opening a
/// screen never plays it.
pub(crate) fn ease(on: bool) -> SpringAnimation<AnimationPhase> {
    SpringAnimation::new(SPRING).to(AnimationPhase::from(on))
}

/// Fades something in as it opens, while its top margin goes between two values.
pub(crate) fn enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
    from: Pixels,
    to: Pixels,
) -> AnimationElement<E> {
    element.with_animation(
        id,
        Animation::new(ENTER).with_easing(ease_out_quint()),
        move |this, at| this.opacity(at).mt(from + (to - from) * at),
    )
}

/// Points right when folded and down when open. Needs a parent with an id.
pub(crate) fn fold_chevron(open: bool, size: Pixels) -> impl IntoElement {
    Icon::new(IconName::ChevronRight)
        .size(size)
        .with_spring("chevron", ease(open), |icon, at| icon.turn(at.0 * 0.25))
}

/// Points down, and up while its menu is open. Needs a parent with an id.
pub(crate) fn menu_chevron(open: bool) -> impl IntoElement {
    Icon::new(IconName::ChevronDown)
        .size(px(12.))
        .with_spring("chevron", ease(open), |icon, at| icon.turn(at.0 * 0.5))
}

/// Turns every animation off when the system asks for less motion.
pub(crate) fn follow_system(cx: &mut App) {
    #[cfg(target_os = "macos")]
    cx.set_reduce_motion(
        objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion(),
    );
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}
