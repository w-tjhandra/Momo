#[derive(Default, Clone, Copy)]
pub struct Input {
    pub delay: f64,
    pub reveal: bool,
    pub hover: bool,
    pub avoid: bool,
    pub near: bool,
    pub keep: bool,
    pub force: bool,
}
#[derive(Default)]
pub struct Visibility {
    pub peek: bool,
    last: f64,
    since: Option<f64>,
}
impl Visibility {
    pub fn wake(&mut self, now: f64) {
        self.last = now;
        self.since = None;
        self.peek = false;
    }
    pub fn update(&mut self, now: f64, i: Input) -> bool {
        if i.keep {
            self.wake(now);
            return false;
        }
        if i.avoid {
            self.peek = i.near;
            self.since = None;
            return self.peek;
        }
        if i.force && (!i.hover || !i.reveal) {
            self.peek = true;
            self.since = None;
            return true;
        }
        if i.hover {
            self.last = now;
            if i.force && self.since.is_none() {
                self.peek = true;
            }
            if i.reveal && now - *self.since.get_or_insert(now) >= 0.15 {
                self.peek = false;
            }
        } else {
            self.since = None;
            self.peek = now - self.last >= i.delay;
        }
        self.peek
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_peek_does_not_reveal_on_entry_with_hover_disabled() {
        let mut v = Visibility::default();
        assert!(v.update(
            1.,
            Input {
                force: true,
                hover: true,
                ..Default::default()
            }
        ));
    }
    #[test]
    fn delay_and_hover() {
        let mut v = Visibility::default();
        let mut i = Input {
            delay: 3.,
            reveal: true,
            ..Default::default()
        };
        assert!(!v.update(0., i));
        assert!(!v.update(2.99, i));
        assert!(v.update(3., i));
        i.hover = true;
        assert!(v.update(4., i));
        assert!(!v.update(4.16, i));
    }
    #[test]
    fn avoid_stays_small_until_pointer_leaves_original_bounds() {
        let mut v = Visibility::default();
        let mut i = Input {
            avoid: true,
            near: true,
            hover: true,
            delay: 3.,
            ..Default::default()
        };
        assert!(v.update(0., i));
        i.hover = false;
        assert!(v.update(1., i));
        i.near = false;
        assert!(!v.update(8., i));
    }
    #[test]
    fn transient_wakes_and_click_only_stays_small() {
        let mut v = Visibility::default();
        let mut i = Input {
            delay: 1.,
            ..Default::default()
        };
        assert!(v.update(3., i));
        i.hover = true;
        assert!(v.update(4., i));
        i.keep = true;
        assert!(!v.update(5., i));
        i.keep = false;
        i.hover = false;
        assert!(!v.update(5.9, i));
    }
}
