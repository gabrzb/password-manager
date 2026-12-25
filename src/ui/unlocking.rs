use rune::Spring;

const PUSH: Spring = Spring::new(0.34, 0.22);
const EJECT: Spring = Spring::new(0.5, 0.0);

const HELD: f64 = 0.42;
const REFUSED: f64 = 1.1;

const LIFT: (f64, f64) = (0.02, 0.3);
const TURN: (f64, f64) = (0.2, 0.8);
/// The halves part here, when the vault page may appear behind them.
const PARTS: (f64, f64) = (0.72, 1.5);
const ARRIVE: (f64, f64) = (1.15, 2.25);
const NAMES: f64 = 1.75;

const SPIN: (f64, f64) = (0.05, 1.0);
const RETRACT: (f64, f64) = (0.35, 1.05);
/// The new vault appears behind the door as soon as it moves.
const SWING: (f64, f64) = (0.95, 2.35);
const LIGHT: (f64, f64) = (1.05, 1.75);
const NEAR: (f64, f64) = (1.45, 2.85);
const FIRST_KEY: (f64, f64) = (2.6, 3.6);

const MEETS: (f64, f64) = (0.0, 0.5);
const TURNS_BACK: (f64, f64) = (0.4, 0.85);
const LOOSENS: (f64, f64) = (0.8, 1.05);
/// The same for every vault, so closing never tells how long the password is.
const CLOSING_TEETH: usize = 8;
const LONGEST_STEP: f64 = 1.0 / 20.0;
/// Long enough for the names over every pin.
const FILM: f64 = 3.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Typing,
    Refused { since: f64, teeth: usize },
    Open { since: f64, teeth: usize },
    Created { since: f64, typed: usize },
    Closing { since: f64 },
    Arriving { since: f64 },
}

/// Everything the login lock shows at one instant.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// Teeth inside the lock, with fractions while the key slides.
    pub key: f32,
    /// How far a refused key shakes to one side, from -1 to 1.
    pub shake: f32,
    /// The pins that the key does not reach leave the line where the lock opens.
    pub lifted: f32,
    pub turn: f32,
    /// The halves of the lock slide off the page behind it.
    pub apart: f32,
}

/// Everything the door of a new vault shows at one instant.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Door {
    pub spin: f32,
    pub retracted: f32,
    pub open: f32,
    pub light: f32,
    pub near: f32,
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
    if p < 0.5 { 4.0 * p.powi(3) } else { 1.0 - (2.0 - 2.0 * p).powi(3) / 2.0 }
}

impl Unlocking {
    /// Starts from the open lock, with the vault behind it.
    pub fn closing() -> Self {
        Unlocking { phase: Phase::Closing { since: 0.0 }, key: CLOSING_TEETH as f32, ..Unlocking::default() }
    }

    /// The halves of the lock close over the list of vaults.
    pub fn arriving_from_vaults() -> Self {
        Unlocking { phase: Phase::Arriving { since: 0.0 }, ..Unlocking::default() }
    }

    pub fn refuse(&mut self, teeth: usize) {
        self.phase = Phase::Refused { since: self.now, teeth };
    }

    pub fn open(&mut self, teeth: usize) {
        self.phase = Phase::Open { since: self.now, teeth };
    }

    pub fn create(&mut self, typed: usize) {
        self.phase = Phase::Created { since: self.now, typed };
    }

    fn opened_for(&self) -> Option<f64> {
        match self.phase {
            Phase::Open { since, .. } | Phase::Created { since, .. } => Some(self.now - since),
            _ => None,
        }
    }

    /// When the vault page may appear, when it is all in sight, and when its key comes in.
    fn cues(&self) -> (f64, f64, (f64, f64)) {
        match self.phase {
            Phase::Created { .. } => (SWING.0, NEAR.1, FIRST_KEY),
            _ => (PARTS.0, PARTS.1, ARRIVE),
        }
    }

    pub fn ready_to_enter(&self) -> bool {
        self.opened_for().is_some_and(|t| t >= self.cues().0)
    }

    pub fn covers_page(&self) -> bool {
        self.opened_for().is_some_and(|t| t < self.cues().1)
    }

    /// How far the big key of the home page is from its place, from 1 to 0.
    pub fn arriving(&self) -> f32 {
        self.opened_for().map_or(0.0, |t| (1.0 - part(t, self.cues().2)).powi(3))
    }

    /// Opacity of the name over a pin of the home page.
    pub fn name(&self, pin: usize) -> f32 {
        let from = NAMES + pin as f64 * 0.05;
        self.opened_for().map_or(1.0, |t| part(t, (from, from + 0.25)))
    }

    /// The door that opens onto a new vault, and how many characters its password has.
    pub fn door(&self) -> Option<(Door, usize)> {
        let Phase::Created { since, typed } = self.phase else {
            return None;
        };
        let at = |span| smooth(part(self.now - since, span));
        Some((Door { spin: at(SPIN), retracted: at(RETRACT), open: at(SWING), light: at(LIGHT), near: at(NEAR) }, typed))
    }

    /// Moves the film and tells whether it needs another frame.
    pub fn step(&mut self, clock: f64, typed: usize, still: bool) -> bool {
        let passed = (clock - self.seen).clamp(0.0, LONGEST_STEP);
        self.seen = clock;
        self.now += passed;
        let now = self.now;
        if self.opened_for().is_some_and(|t| t >= self.cues().2.1.max(FILM)) {
            *self = Unlocking { seen: clock, ..Unlocking::default() };
            return true;
        }
        if let Phase::Refused { since, .. } = self.phase
            && (now - since > REFUSED || still)
        {
            self.phase = Phase::Typing;
        }
        let over = match self.phase {
            Phase::Closing { since } => now - since >= LOOSENS.1,
            Phase::Arriving { since } => now - since >= MEETS.1,
            _ => false,
        };
        if over || (matches!(self.phase, Phase::Closing { .. } | Phase::Arriving { .. }) && (still || typed > 0)) {
            self.phase = Phase::Typing;
        }
        let (target, spring) = match self.phase {
            Phase::Refused { since, teeth } if now - since < HELD => (teeth, PUSH),
            Phase::Refused { .. } if typed == 0 => (0, EJECT),
            Phase::Open { teeth, .. } => (teeth, PUSH),
            Phase::Closing { .. } => (CLOSING_TEETH, PUSH),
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
        let mut pose = Pose { key: self.key.max(0.0), shake: 0.0, lifted: 0.0, turn: 0.0, apart: 0.0 };
        match self.phase {
            Phase::Typing | Phase::Created { .. } => {}
            Phase::Closing { since } => {
                let back = |span| 1.0 - smooth(part(self.now - since, span));
                pose.apart = back(MEETS);
                pose.turn = back(TURNS_BACK);
                pose.lifted = back(LOOSENS);
            }
            Phase::Arriving { since } => pose.apart = 1.0 - smooth(part(self.now - since, MEETS)),
            Phase::Refused { since, .. } => {
                let held = part(self.now - since, (0.0, HELD));
                pose.shake = (held * std::f32::consts::PI * 5.0).sin() * (1.0 - held);
            }
            Phase::Open { since, .. } => {
                let t = self.now - since;
                pose.lifted = 1.0 - (1.0 - part(t, LIFT)).powi(3);
                pose.turn = smooth(part(t, TURN));
                pose.apart = smooth(part(t, PARTS));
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
        assert!(film.iter().all(|pose| pose.key > 5.8 && pose.apart == 0.0));
        assert!(film.iter().any(|pose| pose.shake.abs() > 0.3));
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
        let lifted = first(|pose| pose.lifted == 1.0);
        let turned = first(|pose| pose.turn == 1.0);
        let gone = first(|pose| pose.apart == 1.0);
        assert!(lifted < turned && turned < gone, "{lifted} {turned} {gone}");
        assert!(film[turned].apart < 0.01, "the halves part only once the key is flat");
        assert!(film.windows(2).all(|two| two[0].turn <= two[1].turn && two[0].apart <= two[1].apart));
        assert!(film.iter().all(|pose| pose.key == 6.0));
        assert!(!lock.covers_page());
        run(&mut lock, 3.1, 1.5, 0);
        assert_eq!(lock.pose(), Unlocking::default().pose(), "the length of the password is forgotten");
        assert!(!lock.step(4.7, 0, false));
    }

    #[test]
    fn closing_goes_back_to_the_empty_lock_and_typing_cuts_it_short() {
        let mut lock = Unlocking::closing();
        assert_eq!((lock.pose().apart, lock.pose().turn), (1.0, 1.0));
        let film = run(&mut lock, 0.0, 3.0, 0);
        let parts = |pose: &Pose| [pose.apart, pose.turn, pose.lifted];
        assert!(film.windows(2).all(|two| parts(&two[0]).iter().zip(parts(&two[1])).all(|(a, b)| *a >= b)));
        assert_eq!(lock.pose(), Unlocking::default().pose());
        assert!(!lock.step(3.1, 0, false));

        for mut lock in [Unlocking::closing(), Unlocking::arriving_from_vaults()] {
            run(&mut lock, 0.0, 0.1, 0);
            lock.step(0.12, 1, false);
            assert_eq!((lock.pose().apart, lock.pose().turn), (0.0, 0.0));
        }
    }

    #[test]
    fn reduced_motion_lands_at_once() {
        let mut lock = Unlocking::default();
        lock.step(0.1, 7, true);
        assert_eq!(lock.pose().key, 7.0);
        lock.refuse(7);
        lock.step(0.2, 0, true);
        assert_eq!((lock.pose().key, lock.pose().shake), (0.0, 0.0));
    }

    #[test]
    fn the_door_of_a_new_vault_opens_before_the_camera_arrives() {
        let mut lock = Unlocking::default();
        lock.create(17);
        let doors: Vec<Door> = (1..=200)
            .map_while(|frame| {
                lock.step(frame as f64 / 60.0, 0, false);
                lock.door().map(|(door, _)| door)
            })
            .collect();
        let first = |test: fn(&Door) -> bool| doors.iter().position(test).unwrap();
        assert!(first(|door| door.retracted == 1.0) < first(|door| door.open > 0.01), "bolts leave before it swings");
        assert!(first(|door| door.open == 1.0) < first(|door| door.near == 1.0));
        assert!(!lock.covers_page() && lock.arriving() > 0.0);
        run(&mut lock, 200.0 / 60.0, 1.0, 0);
        assert!(lock.door().is_none());
    }
}
