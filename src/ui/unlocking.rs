use rune::Spring;

const PUSH: Spring = Spring::new(0.34, 0.22);
const EJECT: Spring = Spring::new(0.5, 0.0);

const HELD: f64 = 0.42;
const REFUSED: f64 = 1.1;

const ALIGN: (f64, f64) = (0.0, 0.2);
const TURN: (f64, f64) = (0.2, 0.46);
const POP: f64 = 0.4;
const SWING: (f64, f64) = (0.5, 0.86);
const WITHDRAW: (f64, f64) = (0.62, 0.86);
/// When the vault page may appear behind the lock.
const PARTS: f64 = 0.76;
const PARTED: f64 = 1.3;
const ARRIVE: (f64, f64) = (0.98, 1.7);
const LONGEST_STEP: f64 = 1.0 / 20.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Typing,
    Refused { since: f64, teeth: usize },
    Open { since: f64, teeth: usize },
}

/// Everything the login lock shows at one instant.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// Teeth inside the lock, with fractions while the key slides.
    pub key: f32,
    pub refused: f32,
    /// Teeth of the right password, known only after it opened.
    pub teeth: Option<usize>,
    pub aligned: f32,
    /// Radians.
    pub turn: f32,
    pub pop: f32,
    pub swing: f32,
    pub withdrawn: f32,
    /// The halves of the lock slide off the page behind it.
    pub apart: f32,
}

pub struct Unlocking {
    phase: Phase,
    seen: f64,
    /// Adds up short steps, so a slow frame delays the film instead of cutting it.
    now: f64,
    key: f32,
    speed: f32,
}

impl Default for Unlocking {
    fn default() -> Self {
        Unlocking { phase: Phase::Typing, seen: 0.0, now: 0.0, key: 0.0, speed: 0.0 }
    }
}

fn part(t: f64, (from, to): (f64, f64)) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0) as f32
}

fn smooth(p: f32) -> f32 {
    p * p * (3.0 - 2.0 * p)
}

impl Unlocking {
    pub fn refuse(&mut self, teeth: usize) {
        self.phase = Phase::Refused { since: self.now, teeth };
    }

    pub fn open(&mut self, teeth: usize) {
        self.phase = Phase::Open { since: self.now, teeth };
    }

    fn opened_for(&self) -> Option<f64> {
        match self.phase {
            Phase::Open { since, .. } => Some(self.now - since),
            _ => None,
        }
    }

    pub fn ready_to_enter(&self) -> bool {
        self.opened_for().is_some_and(|t| t >= PARTS)
    }

    pub fn covers_page(&self) -> bool {
        self.opened_for().is_some_and(|t| t < PARTED)
    }

    /// How far the big key of the home page is from its place, from 1 to 0.
    pub fn arriving(&self) -> f32 {
        self.opened_for().map_or(0.0, |t| (1.0 - part(t, ARRIVE)).powi(3))
    }

    /// Moves the film and tells whether it needs another frame.
    pub fn step(&mut self, clock: f64, typed: usize, still: bool) -> bool {
        let passed = (clock - self.seen).clamp(0.0, LONGEST_STEP);
        self.seen = clock;
        self.now += passed;
        let now = self.now;
        if self.opened_for().is_some_and(|t| t >= ARRIVE.1) {
            *self = Unlocking { seen: clock, ..Unlocking::default() };
            return true;
        }
        if let Phase::Refused { since, .. } = self.phase
            && (now - since > REFUSED || still)
        {
            self.phase = Phase::Typing;
        }
        let (target, spring) = match self.phase {
            Phase::Refused { since, teeth } if now - since < HELD => (teeth, PUSH),
            Phase::Refused { .. } if typed == 0 => (0, EJECT),
            Phase::Open { teeth, .. } => (teeth, PUSH),
            _ => (typed, PUSH),
        };
        let target = target as f32;
        if still || ((self.key - target).abs() < 0.001 && self.speed.abs() < 0.01) {
            (self.key, self.speed) = (target, 0.0);
        } else {
            (self.key, self.speed) = spring.sample(self.key, self.speed, target, passed as f32);
        }
        self.key != target || self.speed != 0.0 || self.phase != Phase::Typing
    }

    pub fn pose(&self) -> Pose {
        let mut pose = Pose {
            key: self.key.max(0.0),
            refused: 0.0,
            teeth: None,
            aligned: 0.0,
            turn: 0.0,
            pop: 0.0,
            swing: 0.0,
            withdrawn: 0.0,
            apart: 0.0,
        };
        match self.phase {
            Phase::Typing => {}
            Phase::Refused { since, .. } => {
                let t = self.now - since;
                let held = part(t, (0.0, HELD));
                pose.refused = 1.0 - smooth(part(t, (HELD, REFUSED)));
                pose.turn = 0.16 * (held * std::f32::consts::PI * 5.0).sin() * (1.0 - held);
                pose.key = (pose.key + 0.09 * (held * 34.0).sin() * (1.0 - held)).max(0.0);
            }
            Phase::Open { since, teeth } => {
                let t = self.now - since;
                pose.teeth = Some(teeth);
                pose.aligned = smooth(part(t, ALIGN));
                pose.turn = smooth(part(t, TURN)) * std::f32::consts::FRAC_PI_2;
                pose.pop = Spring::new(0.3, 0.45).sample(0.0, 0.0, 1.0, (t - POP).max(0.0) as f32).0;
                pose.swing = smooth(part(t, SWING));
                pose.withdrawn = part(t, WITHDRAW).powi(2);
                pose.apart = smooth(part(t, (PARTS, PARTED)));
            }
        }
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lock: &mut Unlocking, from: f64, seconds: f64, typed: usize) -> Vec<Pose> {
        let frames = (seconds * 60.0).round() as usize;
        (1..=frames)
            .map(|frame| {
                lock.step(from + frame as f64 / 60.0, typed, false);
                lock.pose()
            })
            .collect()
    }

    #[test]
    fn the_key_follows_what_is_typed_and_then_rests() {
        let mut lock = Unlocking::default();
        let film = run(&mut lock, 0.0, 0.1, 1);
        assert!(film[0].key > 0.0 && film[0].key < 0.5, "{:?}", film[0]);
        run(&mut lock, 0.1, 1.5, 5);
        assert_eq!(lock.pose().key, 5.0);
        assert!(!lock.step(1.7, 5, false), "a resting lock asks for no more frames");
        run(&mut lock, 1.7, 1.5, 2);
        assert_eq!(lock.pose().key, 2.0);
    }

    #[test]
    fn a_wrong_password_holds_the_key_and_then_throws_it_out() {
        let mut lock = Unlocking::default();
        run(&mut lock, 0.0, 1.5, 6);
        lock.refuse(6);
        let film = run(&mut lock, 1.5, 0.3, 0);
        assert!(film.iter().all(|pose| pose.key > 5.8 && pose.teeth.is_none()));
        assert!(film.iter().any(|pose| pose.turn.abs() > 0.05));
        run(&mut lock, 1.8, 2.0, 0);
        assert_eq!(lock.pose(), Unlocking::default().pose());
    }

    #[test]
    fn opening_goes_in_order_and_never_back() {
        let mut lock = Unlocking::default();
        run(&mut lock, 0.0, 1.5, 6);
        lock.open(6);
        let film = run(&mut lock, 1.5, 1.6, 0);
        let first = |test: fn(&Pose) -> bool| film.iter().position(test).unwrap();
        let aligned = first(|pose| pose.aligned == 1.0);
        let turned = first(|pose| pose.turn > 1.57);
        let swung = first(|pose| pose.swing == 1.0);
        let gone = first(|pose| pose.apart == 1.0);
        assert!(aligned < first(|pose| pose.turn > 0.1) && turned < swung && swung < gone, "{aligned} {turned} {swung} {gone}");
        assert!(film.windows(2).all(|two| two[0].turn <= two[1].turn && two[0].apart <= two[1].apart));
        assert!(film.iter().all(|pose| pose.key == 6.0));
        assert!(!lock.covers_page());
        run(&mut lock, 3.1, 0.3, 0);
        assert_eq!(lock.pose(), Unlocking::default().pose(), "the length of the password is forgotten");
        assert!(!lock.step(3.5, 0, false));
    }

    #[test]
    fn reduced_motion_lands_at_once() {
        let mut lock = Unlocking::default();
        lock.step(0.1, 7, true);
        assert_eq!(lock.pose().key, 7.0);
        lock.refuse(7);
        lock.step(0.2, 0, true);
        assert_eq!((lock.pose().key, lock.pose().refused), (0.0, 0.0));
    }
}
