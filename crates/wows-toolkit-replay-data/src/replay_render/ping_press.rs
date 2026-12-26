//! Telling a click that pings the map from a drag, a double click and a press meant for something
//! else.

use std::time::Duration;
use std::time::Instant;

/// How far the pointer may move under a held button and still be clicking, in element pixels.
const CLICK_TRAVEL: f32 = 4.0;

/// How soon a click near another is the second of a double click, which already means something on
/// a map.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// A press on a map that pings it if it is let go as a click. Points are in element pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct PingPress {
    pressed: Option<[f32; 2]>,
    last_click: Option<(Instant, [f32; 2])>,
}

impl PingPress {
    /// The button went down at `at`.
    pub fn press(&mut self, at: [f32; 2]) {
        self.pressed = Some(at);
    }

    /// The pointer moved to `at`. Once it is far enough from the press it is dragging.
    pub fn moved(&mut self, at: [f32; 2]) {
        if self.pressed.is_some_and(|from| !near(from, at)) {
            self.pressed = None;
        }
    }

    /// The press is for something else.
    pub fn forget(&mut self) {
        self.pressed = None;
    }

    /// The button was let go at `at`. Whether that is a click, and not the second of a double
    /// click.
    pub fn let_go(&mut self, at: [f32; 2]) -> bool {
        if self.pressed.take().is_none() {
            return false;
        }
        let now = Instant::now();
        let second = self.last_click.is_some_and(|(then, place)| now - then < DOUBLE_CLICK && near(place, at));
        self.last_click = (!second).then_some((now, at));

        !second
    }
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= CLICK_TRAVEL
}
