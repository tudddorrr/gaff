use super::live_agent::{tick_bar, tick_mark};
use super::*;

#[test]
fn a_mark_holds_half_a_second_then_fades_before_it_clears() {
    let mut mark = None;

    assert!(tick_mark(&mut mark, Some((0, Some("r1".to_string()))), 1.0));
    assert!(!tick_mark(&mut mark, None, 1.1));
    assert!(!tick_mark(&mut mark, None, 1.55));
    assert!(tick_mark(&mut mark, None, 1.61));

    let held = mark.as_ref().expect("the mark fades");

    assert_eq!(held.opacity, 1.0);
    assert!(tick_mark(&mut mark, None, 1.785));

    let fading = mark.as_ref().expect("the mark is still fading");

    assert!(
        (fading.opacity - 0.5).abs() < 0.01,
        "the mark stands at {} halfway through its fade",
        fading.opacity
    );

    assert!(tick_mark(&mut mark, None, 1.97));
    assert!(mark.is_none());
}

#[test]
fn the_agent_bar_rises_then_falls_over_its_slide_time() {
    let mut bar = None;
    let live = Some(("You".to_string(), Message::AgentThinking));

    assert!(tick_bar(&mut bar, live.clone(), 0.0));
    assert!(tick_bar(&mut bar, live.clone(), 0.14));

    let rising = bar.as_ref().expect("the bar is rising");

    assert!(
        rising.progress > 0.5 && rising.progress < 1.0,
        "the bar stands at {} halfway up",
        rising.progress
    );

    assert!(tick_bar(&mut bar, live, 0.3));
    assert_eq!(bar.as_ref().map(|view| view.progress), Some(1.0));

    assert!(tick_bar(&mut bar, None, 0.31));
    assert!(tick_bar(&mut bar, None, 0.45));

    let falling = bar.as_ref().expect("the bar is falling");

    assert!(
        falling.progress > 0.0 && falling.progress < 1.0,
        "the bar stands at {} halfway down",
        falling.progress
    );

    assert!(tick_bar(&mut bar, None, 0.7));
    assert!(bar.is_none());
}
