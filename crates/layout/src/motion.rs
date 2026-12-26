//! Critically damped springs for item rectangles. A new target keeps the current speed,
//! so an animation can be redirected at any moment without restarting.

use std::{collections::HashMap, hash::Hash};

use crate::Rect;

/// Spring stiffness; with 24 a move looks finished after about 280 ms.
const POSITION_RATE: f32 = 24.0;
const FADE_PER_SECOND: f32 = 5.0;
/// Items travelling further than this many viewport heights fade in instead of flying.
const FAR_FACTOR: f32 = 1.5;
const SETTLED_DISTANCE: f32 = 0.4;
const SETTLED_SPEED: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub rect: Rect,
    pub opacity: f32,
    /// The item is no longer part of the layout and is fading out.
    pub leaving: bool,
}

#[derive(Clone, Copy)]
struct State {
    current: [f32; 4],
    velocity: [f32; 4],
    target: [f32; 4],
    opacity: f32,
    leaving: bool,
    /// Where it reappears after fading out, for a tile sent too far to fly.
    home: Option<[f32; 4]>,
}

fn values(rect: Rect) -> [f32; 4] {
    [rect.x, rect.y, rect.width, rect.height]
}

fn rect(values: [f32; 4]) -> Rect {
    Rect::new(values[0], values[1], values[2], values[3])
}

impl State {
    fn at_rest(target: Rect, opacity: f32) -> Self {
        let values = values(target);
        Self { current: values, velocity: [0.0; 4], target: values, opacity, leaving: false, home: None }
    }

    fn settled(&self) -> bool {
        self.current == self.target && self.opacity == if self.leaving { 0.0 } else { 1.0 }
    }

    fn step(&mut self, seconds: f32) {
        let decay = (-POSITION_RATE * seconds).exp();
        for axis in 0..4 {
            let offset = self.current[axis] - self.target[axis];
            let drift = self.velocity[axis] + POSITION_RATE * offset;
            let next = (offset + drift * seconds) * decay;
            let speed = (self.velocity[axis] - POSITION_RATE * drift * seconds) * decay;
            if next.abs() < SETTLED_DISTANCE && speed.abs() < SETTLED_SPEED {
                self.current[axis] = self.target[axis];
                self.velocity[axis] = 0.0;
            } else {
                self.current[axis] = self.target[axis] + next;
                self.velocity[axis] = speed;
            }
        }
        let change = FADE_PER_SECOND * seconds;
        self.opacity = if self.leaving { (self.opacity - change).max(0.0) } else { (self.opacity + change).min(1.0) };
    }
}

/// Animated rectangles, one per item identity.
pub struct Motion<K> {
    states: HashMap<K, State>,
    enabled: bool,
}

impl<K: Copy + Eq + Hash> Default for Motion<K> {
    fn default() -> Self {
        Self { states: HashMap::new(), enabled: true }
    }
}

impl<K: Copy + Eq + Hash> Motion<K> {
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.finish();
        }
    }

    /// Gives every item its new place. `viewport` is the visible part, in the same coordinates.
    pub fn retarget(&mut self, targets: impl IntoIterator<Item = (K, Rect)>, viewport: Rect) {
        let first_layout = self.states.is_empty();
        let mut previous = std::mem::take(&mut self.states);
        let far = viewport.height.max(1.0) * FAR_FACTOR;
        for (key, target) in targets {
            let state = match previous.remove(&key) {
                Some(mut state) => {
                    state.leaving = false;
                    state.home = None;
                    let was_visible = rect(state.current).intersects(&viewport);
                    let will_be_visible = target.intersects(&viewport);
                    let travel = (state.current[0] - target.x).hypot(state.current[1] - target.y);
                    if !was_visible && !will_be_visible {
                        State::at_rest(target, 1.0)
                    } else if travel > far {
                        if was_visible && !will_be_visible {
                            state.leaving = true;
                            state.home = Some(values(target));
                            state.target = state.current;
                            state.velocity = [0.0; 4];
                            state
                        } else {
                            State::at_rest(target, 0.0)
                        }
                    } else {
                        state.target = values(target);
                        state
                    }
                }
                // Nothing to move from, so the first layout appears at once.
                None => State::at_rest(target, if first_layout { 1.0 } else { 0.0 }),
            };
            self.states.insert(key, state);
        }
        for (key, mut state) in previous {
            if rect(state.current).intersects(&viewport) && state.opacity > 0.0 {
                state.leaving = true;
                state.target = state.current;
                state.velocity = [0.0; 4];
                self.states.insert(key, state);
            }
        }
        if !self.enabled {
            self.finish();
        }
    }

    /// Moves everything at once; targets stay, so whatever no longer matches them glides back.
    pub fn shift(&mut self, delta_x: f32, delta_y: f32) {
        for state in self.states.values_mut() {
            state.current[0] += delta_x;
            state.current[1] += delta_y;
        }
    }

    /// Advances time. Returns true while something is still moving.
    pub fn step(&mut self, seconds: f32) -> bool {
        // A long pause (a hidden window) must not look like a jump.
        let seconds = seconds.clamp(0.0, 1.0 / 30.0);
        let mut moving = false;
        self.states.retain(|_, state| {
            if !state.settled() {
                state.step(seconds);
                if state.opacity == 0.0
                    && let Some(home) = state.home.take()
                {
                    *state = State {
                        current: home,
                        target: home,
                        velocity: [0.0; 4],
                        opacity: 1.0,
                        leaving: false,
                        home: None,
                    };
                }
                moving |= !state.settled();
            }
            !(state.leaving && state.opacity == 0.0)
        });
        moving
    }

    pub fn finish(&mut self) {
        self.states.retain(|_, state| !state.leaving || state.home.is_some());
        for state in self.states.values_mut() {
            if let Some(home) = state.home.take() {
                state.target = home;
                state.leaving = false;
            }
            state.current = state.target;
            state.velocity = [0.0; 4];
            state.opacity = 1.0;
        }
    }

    pub fn is_moving(&self) -> bool {
        self.states.values().any(|state| !state.settled())
    }

    pub fn frame(&self, key: K) -> Option<Frame> {
        self.states.get(&key).map(|state| Frame {
            rect: rect(state.current),
            opacity: state.opacity,
            leaving: state.leaving,
        })
    }

    /// Items that are on screen right now, including ones passing through or fading out.
    pub fn visible(&self, viewport: Rect) -> impl Iterator<Item = (K, Frame)> {
        self.states.iter().filter(move |(_, state)| rect(state.current).intersects(&viewport)).map(|(key, state)| {
            (*key, Frame { rect: rect(state.current), opacity: state.opacity, leaving: state.leaving })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Rect = Rect::new(0.0, 0.0, 800.0, 600.0);
    const FRAME: f32 = 1.0 / 144.0;

    fn tile(x: f32, y: f32) -> Rect {
        Rect::new(x, y, 100.0, 100.0)
    }

    fn run(motion: &mut Motion<u32>, seconds: f32) {
        for _ in 0..(seconds / FRAME).round() as usize {
            motion.step(FRAME);
        }
    }

    #[test]
    fn a_tile_sent_far_away_fades_where_it_was_instead_of_vanishing() {
        let mut motion = Motion::default();
        motion.retarget([(1, tile(0.0, 0.0))], VIEWPORT);
        motion.retarget([(1, tile(0.0, 5000.0))], VIEWPORT);
        motion.step(FRAME);
        let frame = motion.frame(1).unwrap();
        assert_eq!(frame.rect.y, 0.0, "still where it was");
        assert!(frame.opacity > 0.9 && frame.leaving);
        run(&mut motion, 1.0);
        let frame = motion.frame(1).unwrap();
        assert_eq!((frame.rect.y, frame.opacity, frame.leaving), (5000.0, 1.0, false), "then it is at its new place");
    }

    #[test]
    fn a_shifted_view_glides_back_instead_of_jumping() {
        let mut motion = Motion::default();
        motion.retarget([(1, tile(300.0, 200.0))], VIEWPORT);
        motion.shift(-260.0, -38.0);
        let frame = motion.frame(1).unwrap().rect;
        assert_eq!((frame.x, frame.y), (40.0, 162.0));
        run(&mut motion, 1.0);
        assert_eq!(motion.frame(1).unwrap().rect, tile(300.0, 200.0));
    }

    #[test]
    fn moves_are_gradual_and_finish_on_target() {
        let mut motion = Motion::default();
        motion.retarget([(1, tile(0.0, 0.0))], VIEWPORT);
        assert!(!motion.is_moving(), "the first layout appears at once");
        motion.retarget([(1, tile(300.0, 0.0))], VIEWPORT);
        let mut previous = 0.0;
        while motion.step(FRAME) {
            let x = motion.frame(1).unwrap().rect.x;
            assert!(x >= previous, "no overshoot or jitter");
            assert!(x - previous < 40.0, "no jump between frames");
            previous = x;
        }
        assert_eq!(motion.frame(1).unwrap().rect.x, 300.0);
    }

    #[test]
    fn retargeting_midway_continues_from_the_current_position_and_speed() {
        let mut motion = Motion::default();
        motion.retarget([(1, tile(0.0, 0.0))], VIEWPORT);
        motion.retarget([(1, tile(300.0, 0.0))], VIEWPORT);
        run(&mut motion, 0.05);
        let before = motion.frame(1).unwrap().rect.x;
        motion.retarget([(1, tile(0.0, 0.0))], VIEWPORT);
        assert_eq!(motion.frame(1).unwrap().rect.x, before);
        motion.step(FRAME);
        assert!(motion.frame(1).unwrap().rect.x > before, "momentum carries on for a moment");
        run(&mut motion, 1.0);
        assert_eq!(motion.frame(1).unwrap().rect.x, 0.0);
    }

    #[test]
    fn new_items_fade_in_and_removed_items_fade_out() {
        let mut motion = Motion::default();
        motion.retarget([(1, tile(0.0, 0.0))], VIEWPORT);
        motion.retarget([(2, tile(0.0, 0.0))], VIEWPORT);
        assert_eq!(motion.frame(2).unwrap().opacity, 0.0);
        assert!(motion.frame(1).unwrap().leaving);
        run(&mut motion, 1.0);
        assert_eq!(motion.frame(1), None);
        assert_eq!(motion.frame(2).unwrap().opacity, 1.0);
    }

    #[test]
    fn distant_items_fade_instead_of_flying_and_disabled_motion_snaps() {
        let mut motion = Motion::default();
        motion.retarget([(1, tile(0.0, 100_000.0))], VIEWPORT);
        motion.retarget([(1, tile(0.0, 100.0))], VIEWPORT);
        let frame = motion.frame(1).unwrap();
        assert_eq!((frame.rect.y, frame.opacity), (100.0, 0.0));
        motion.set_enabled(false);
        motion.retarget([(1, tile(500.0, 100.0))], VIEWPORT);
        assert_eq!(motion.frame(1).unwrap().rect.x, 500.0);
        assert!(!motion.is_moving());
    }
}
