mod animal;
mod dance;
mod human;
#[cfg(test)]
mod sim_tests;
#[cfg(test)]
mod vdesk;

use crate::win::RECT;

use crate::brain::{Behavior, Brain, Effort, Feel, Personality};
use crate::character::{holds, Glyph, Key, DANGLE, ROLL, RUN, SIT_STYLES, WALK};
use crate::games::{PetCmd, PetInfo};
use crate::mischief::{GrabState, Mischief};
use crate::music::{Beat, Groove};
use crate::needs::{Needs, FOOD_PRICE};
use crate::props::{MarkKind, Ball, BallKind, Bowl, CursorState, FakeCursor, Gift, Poop, Props, Wc};
use crate::rng::Rng;
use crate::scene::{Exercise, Gear, Scene, SceneKind, View};
use crate::sound::Sfx;
use crate::talk::Topic;
use crate::voxel::Species;
use crate::world::{self, Surface, Wall, World};

const GRAVITY: f32 = 2400.0;
const MAX_FALL: f32 = 2600.0;
const WORK_TIME: f32 = 60.0;
/// Affection gained per second of time spent with the user: games, quiet scenes, play, movies.
const TOGETHER_FONDNESS: f32 = 0.08;
const COIN_EVERY: f32 = 9.0;
/// Idle time (no user interaction) before the pet naps or plays by itself.
const LONELY_AFTER: f32 = 120.0;
/// Idle time before the pet may play with text/icons of the app behind it.
const MISCHIEF_AFTER: f32 = 20.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Idle,
    Walk,
    Loaf,
    Sit,
    Lie,
    Groom,
    Sleep,
    Happy,
    Alert,
    Chase,
    Air,
    Drag,
    Eat,
    Work,
    Crouch,
    Kick,
    Watch,
    Carry,
    /// Carries its empty bowl around begging for food.
    Beg,
    Poop,
    /// Inside the WC (not drawn).
    Hidden,
    /// Angry: hunting the cursor.
    Hunt,
    /// Angry: carrying the cursor away in its mouth.
    Grab,
    /// Pawing at a cursor that stays still.
    Swat,
    /// Climbing up or down a window side or screen edge.
    Climb,
    /// Lost a game: lies down sulking, with tears.
    Sulk,
    /// Plays a scripted key sequence (see `play`).
    Act,
    /// Rolling over along the ground.
    Roll,
    /// Peeing on the spot (animals).
    Pee,
    /// Goes off to the nearest corner and sits there: sulking with its back turned while angry,
    /// hunched and teary when left alone too long (`corner_sad`).
    Corner,
}

/// Big screen-sized tricks the app plays for the pet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stunt {
    /// Holds a giant hand (or paw) up over half of the screen.
    Cover,
    /// Holds out a giant bouquet.
    Flowers,
    /// Throws a poop at the screen.
    Throw,
    /// Giant hand gestures: hi, a raised fist, pointing, shush, the sole of a foot, flexing,
    /// pointing at the viewer, a finger heart, OK, thumbs up and down, the back of the hand, a
    /// fist bump toward the viewer, two hands in a heart, and a V.
    Hi,
    Fist,
    Point,
    Shush,
    Foot,
    Flex,
    You,
    FingerHeart,
    Ok,
    ThumbUp,
    ThumbDown,
    Back,
    Bump,
    Heart,
    Peace,
}

impl Stunt {
    /// The hand gestures, in menu order (the first five also on keys 1..5).
    pub const GESTURES: [Stunt; 15] = [
        Stunt::Hi,
        Stunt::Fist,
        Stunt::Point,
        Stunt::Shush,
        Stunt::Foot,
        Stunt::Flex,
        Stunt::You,
        Stunt::FingerHeart,
        Stunt::Ok,
        Stunt::ThumbUp,
        Stunt::ThumbDown,
        Stunt::Back,
        Stunt::Bump,
        Stunt::Heart,
        Stunt::Peace,
    ];
}

const HOLD_OUT_PAW: Seq = &[(Key::Reach, 4.6), (Key::Happy, 0.6)];
const HOLD_OUT_ARMS: Seq = &[(Key::Reach, 4.6), (Key::Happy, 0.6)];
const GIVE_PAW: Seq = &[(Key::Shy, 4.6), (Key::Happy, 1.0)];
const THROW_PAW: Seq = &[(Key::Crouch, 0.35), (Key::Paw, 0.3), (Key::Happy, 1.2)];
const THROW_ARMS: Seq = &[(Key::Squat, 0.35), (Key::ArmsUp, 0.3), (Key::Happy, 1.2)];
const FOOT_ARMS: Seq = &[(Key::Leg, 4.6), (Key::Happy, 0.6)];
const FOOT_PAW: Seq = &[(Key::Pee, 4.6), (Key::Happy, 0.6)];
const PUNCH: Seq = &[(Key::Punch, 0.35), (Key::Stand, 0.15)];
const KICK: Seq = &[(Key::Kick, 0.4), (Key::Stand, 0.15)];
/// Seconds a giant hand or bouquet is held out.
pub const STUNT_HOLD: f32 = 5.0;
/// Seconds a trick the user asked for is held out (the same key again, or dragging the pet,
/// pulls it back sooner).
pub const STUNT_HOLD_USER: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Activity {
    None,
    Feed,
    Work,
    Ball,
    Toy,
    Mischief,
    Bath,
    Wc,
    /// Playing a minigame; the game steers the pet through `game_cmd`.
    Game,
    /// Sleeping in its bed (human) or basket (animal).
    Sleep,
    /// Human exercise session (see `ex`).
    Exercise,
    /// Human playing a video game alone.
    Gaming,
    /// Autonomous play / social behavior (see `play_kind`).
    Play,
    /// Human: make-up and hair at the dressing table.
    Beauty,
    /// Doing something with the other pet (see `Social`).
    Social,
    /// Dancing, swaying or humming along to the music playing (see `dance`).
    Dance,
}

/// What two pets do together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Social {
    /// Walk up to each other, sniff and say hello.
    Greet,
    /// Run after the other pet.
    Chase,
    /// Run away from it.
    Flee,
    /// Arch, hiss and scuffle.
    Fight,
    /// Join in when the user plays with the other pet: run after its toy and bat it about.
    Play,
    /// Holds the laser pointer in its mouth for the other pet to chase the dot.
    Laser,
    /// Leads a walk somewhere with the other one alongside.
    Lead(Outing),
    /// Walks along with the one leading.
    Tag(Outing),
    /// Does make-up and poses beside the other one at the dressing table.
    Primp,
    /// Squares up and quarrels (a couple makes up after).
    Argue,
    /// A couple's hug.
    Hug,
    /// The man goes over and kisses the woman, who turns shy.
    Kiss,
    /// Walks over to a pet that just came into the room and waves hello.
    Wave,
    /// Goes to see the animals of a yard (the buddy is the animal, or the yard's front).
    Visit(Visiting),
}

/// What the pet does with the animals of a yard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visiting {
    /// Strokes one (a person) or sniffs at it.
    Pat,
    /// Runs after one that runs away.
    Chase,
    /// Feeds them all and cleans up.
    Tend,
    /// Climbs on its back and is carried about.
    Ride,
    /// Leads it about on a lead.
    Walk,
    /// Runs it down and carries it about for a while.
    Catch,
}

/// Seconds of a ride or a walk, of running after an animal to catch it (it tires and stops for the
/// last `VISIT_TIRED`), and of carrying it.
const VISIT_LONG: f32 = 35.0;
const VISIT_RUN: f32 = 11.0;
const VISIT_TIRED: f32 = 7.5;
const VISIT_CARRY: f32 = 16.0;

/// Seconds a pet runs after an animal.
const VISIT_CHASE: f32 = 6.0;

/// What a walk together is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outing {
    Walk,
    /// Two friends go shopping and come back with bags.
    Shopping,
    /// A couple strolls side by side.
    Date,
    /// A person walks the animal on a lead.
    Dog,
}

/// A curved walk across the screen (free-roam mode): a quadratic Bézier from `a` to `b`.
#[derive(Clone, Copy, Debug)]
struct RoamPath {
    a: (f32, f32),
    c: (f32, f32),
    b: (f32, f32),
    t: f32,
    len: f32,
}

impl RoamPath {
    fn at(&self, t: f32) -> (f32, f32) {
        let u = 1.0 - t;
        (
            u * u * self.a.0 + 2.0 * u * t * self.c.0 + t * t * self.b.0,
            u * u * self.a.1 + 2.0 * u * t * self.c.1 + t * t * self.b.1,
        )
    }
}

/// Where the other pet is, as this pet sees it.
#[derive(Clone, Copy, Debug)]
pub struct Buddy {
    pub x: f32,
    pub y: f32,
    pub half_w: f32,
    /// The toy the other pet is playing with: x, y, lying on the ground.
    pub toy: Option<(f32, f32, bool)>,
    pub facing: f32,
    pub human: bool,
    pub female: bool,
    /// What the other one is doing with this pet.
    pub social: Option<Social>,
}

impl Buddy {
    pub fn of(p: &Pet, toy: Option<(f32, f32, bool)>) -> Self {
        Buddy { x: p.x, y: p.y, half_w: p.half_w, toy, facing: p.facing, human: p.human, female: p.female, social: p.social() }
    }
}

/// High-level state of the pet (one at a time); effects like emotes or the dream bubble run on top.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Walking,
    Running,
    Playing,
    Eating,
    Bathing,
    Sleeping,
    WakingUp,
    Working,
    Gaming,
    Exercising,
    Interacting,
    Mischief,
    Toilet,
    Cleaning,
    Beauty,
    Talking,
    Thinking,
    Sad,
    Crying,
    Dancing,
}

/// Body area under the cursor (decides how the pet reacts to being touched).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    Head,
    Chin,
    Body,
    Belly,
    Tail,
}

/// Autonomous play and social behaviors (Activity::Play).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlayKind {
    /// Carries a copy of the cursor off somewhere.
    CarryCursor,
    /// Lies down right where the cursor is.
    LieOnCursor,
    /// Sits and stares at the cursor, may pounce.
    WatchCursor,
    /// Walks up to the cursor asking to play.
    Approach,
    /// Brings the user a present.
    Gift,
    /// Chases the red dot of the laser pointer.
    Laser,
    /// Goes over to the movie theater and sits watching it (see `movie`).
    Movie,
    /// Climbs its play tower ledge by ledge and rests on top (see `gym`).
    Gym,
}

/// What the pet does with a UI element it found (overlay copies only).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MisKind {
    /// Swat it flying, or carry it off and throw it.
    Toss,
    /// Push it sideways along its line.
    Push,
    /// Knock it crooked in place.
    Tilt,
    /// Claw marks over it.
    Scratch,
    /// Lie down on top of it.
    Cover,
    /// Spin it like a top; it stops crooked.
    Spin,
    /// Bat it straight up into the air.
    Bat,
    /// Shake it in place.
    Wiggle,
    /// Chew a chunk out of it.
    Bite,
    /// Jumble the words of a line of text.
    Scramble,
}

/// What follows a one-shot scripted animation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AfterAct {
    Idle,
    WalkAway,
    /// Runs to the cursor (happy the user is back).
    Approach,
    /// Finished digging: leave the hole and walk off with muddy paws.
    Hole,
}

/// Feeling shown by the scripted animation playing now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FeelAnim {
    None,
    Sad,
    Cry,
    Shy,
}

const BORED: Seq = &[(Key::ChinRest, 2.5), (Key::Sad, 1.0), (Key::SitBack, 1.8), (Key::ChinRest, 2.0), (Key::Blink, 0.2)];
const LONELY: Seq = &[(Key::Sad, 2.0), (Key::SitKnee, 2.2), (Key::Sad, 1.6), (Key::ChinRest, 1.5)];
/// People mostly stand to mope: a sigh, a long look away with the back turned.
const BORED_HUMAN: Seq = &[(Key::Sad, 1.2), (Key::Back, 2.0), (Key::Blink, 0.2), (Key::Stand, 0.6), (Key::ChinRest, 1.6)];
const LONELY_HUMAN: Seq = &[(Key::Sad, 2.0), (Key::Back, 2.4), (Key::Sad, 1.6), (Key::Blink, 0.2)];
const CRY: Seq = &[(Key::Cry0, 0.45), (Key::Cry1, 0.45)];
const REUNION: Seq = &[(Key::Alert, 0.5), (Key::Cry1, 0.6), (Key::Happy, 0.4), (Key::ArmsUp, 0.4), (Key::Happy, 0.4)];
/// Startled by its own fart, glances round, then plays innocent.
/// Affection below which the pet turns cold and keeps away; above `FOND` it dotes on the user.
const COLD: f32 = 30.0;
const FOND: f32 = 75.0;
/// Shortest wait between two times a person hums or whistles on its own (s).
const HUM_GAP: f32 = 90.0;

/// Back-and-forth swings while carried before the pet gets dizzy, and before it is sick.
const SHAKE_DIZZY: f32 = 6.0;
const SHAKE_SICK: f32 = 16.0;

/// Staggers about after being shaken.
const DIZZY: Seq = &[(Key::Tilt, 0.35), (Key::Shake0, 0.25), (Key::Tilt, 0.35), (Key::Shake1, 0.25), (Key::Tired, 0.45), (Key::Tilt, 0.35), (Key::Blink, 0.3)];
/// Shaken far too long: heaves twice, throws up, then mopes.
const VOMIT: Seq = &[(Key::Tilt, 0.4), (Key::Crouch, 0.3), (Key::Tired, 0.25), (Key::Crouch, 0.9), (Key::Tired, 0.6), (Key::Sad, 0.8), (Key::Blink, 0.3)];
const FART: Seq = &[(Key::Alert, 0.5), (Key::Tilt, 0.5), (Key::Shy, 0.9), (Key::Happy, 0.4)];
const SHY: Seq = &[(Key::Shy, 1.4), (Key::Tilt, 0.4), (Key::Shy, 0.8), (Key::Happy, 0.4)];
const TALK: Seq = &[(Key::Stand, 0.35), (Key::Nod, 0.2), (Key::Stand, 0.4), (Key::Tilt, 0.35), (Key::Blink, 0.15)];
const THINK: Seq = &[(Key::Spoon, 1.2), (Key::Tilt, 0.5)];
const GROOM: Seq = &[(Key::Comb, 0.8), (Key::Tilt, 0.4), (Key::Pose, 0.9), (Key::Happy, 0.4)];

/// Activity phases shared by all scene activities; activities may add their own after PH_MAIN.
const PH_GO: u8 = 0;
const PH_ENTER: u8 = 1;
const PH_MAIN: u8 = 2;
const PH_EXIT: u8 = 3;
/// Animal bath: the basin is out, waiting for the user to put the pet in.
const PH_WAIT: u8 = 10;
/// Carrying the cursor: the user took it back, so the pet runs after it.
const PH_CHASE: u8 = 11;
/// Longest the pet carries the mouse pointer off (seconds, across re-grabs).
pub const CARRY_TIME: f32 = 30.0;
/// How long it runs after the pointer the user snatched back.
const CHASE_BACK: f32 = 10.0;

/// Speed (vx, vy) that throws something from (x, y) up at `vy` (negative) so that it falls
/// through (tx, ty).
fn throw_to(x: f32, y: f32, tx: f32, ty: f32, vy: f32) -> (f32, f32) {
    let drop = (ty - y).max(0.0);
    let t = (-vy + (vy * vy + 2.0 * GRAVITY * drop).sqrt()) / GRAVITY;
    (((tx - x) / t.max(0.1)).clamp(-3000.0, 3000.0), vy)
}

/// Longest cursor chase/grab in one go (s); then the pet rests from it for a while.
const CURSOR_PLAY: f32 = 10.0;

type Seq = &'static [(Key, f32)];

const YAWN: Seq = &[(Key::Stand, 0.2), (Key::Yawn, 1.1), (Key::Blink, 0.3), (Key::Stand, 0.2)];
/// Half asleep on its feet: eyes rubbed or drooping, yawning.
const DROWSY_HUMAN: Seq = &[(Key::Blink, 0.6), (Key::RubEyes, 0.9), (Key::Yawn, 1.1), (Key::Blink, 0.8), (Key::Stand, 0.3)];
const DROWSY_ANIMAL: Seq = &[(Key::SitBlink, 0.9), (Key::Yawn, 1.1), (Key::SitBlink, 1.2), (Key::Sit, 0.3)];
/// How long a pet woken at night stays up before going back to bed, seconds.
const GROGGY: f32 = 25.0;
const STRETCH: Seq = &[(Key::Stretch, 1.1), (Key::Yawn, 0.8), (Key::Stand, 0.3)];
const GREET: Seq = &[(Key::Wave0, 0.3), (Key::Wave1, 0.3), (Key::Wave0, 0.3), (Key::Wave1, 0.3), (Key::Happy, 0.6)];
const STARE: Seq = &[(Key::Alert, 2.2), (Key::Blink, 0.15), (Key::Alert, 1.0)];
const ANNOYED: Seq = &[(Key::Angry, 0.5), (Key::Paw, 0.2), (Key::Angry, 0.6)];
/// How long the sitting-down step shows before the pet is seated.
const SIT_DOWN_SECS: f32 = 0.18;
const SPRAWL: Seq = &[(Key::Sprawl, 1.0)];
const PLEAD: Seq = &[(Key::Beg, 1.6), (Key::Tilt, 0.4), (Key::Beg, 1.2), (Key::Blink, 0.2)];
const BACK: Seq = &[(Key::Back, 1.0)];
const BACK_SIT: Seq = &[(Key::BackSit, 1.0)];
/// Helpless with laughter on the floor: shaking, rolling onto the back and over again.
const GIGGLE_HUMAN: Seq = &[(Key::Sprawl, 0.2), (Key::LieBlink, 0.18), (Key::Sprawl, 0.2), (Key::LieBlink, 0.18), (Key::BellyUp, 0.45), (Key::LieBlink, 0.2), (Key::Sprawl, 0.3)];
const GIGGLE_ANIMAL: Seq = &[(Key::Sprawl, 0.3), (Key::LieBlink, 0.2), (Key::BellyUp, 0.45), (Key::LieBlink, 0.15), (Key::BellyUp, 0.45), (Key::LieBlink, 0.2)];
/// Seconds of stroking that make it collapse laughing, how long it goes on after the hand
/// stops, and the longest fit.
const TICKLE_TIME: f32 = 3.0;
const FIT_TAIL: f32 = 1.6;
const FIT_MAX: f32 = 15.0;
const BELLY: Seq = &[(Key::Lie, 0.3), (Key::BellyUp, 2.6), (Key::Lie, 0.4)];
/// Rolling about on its back with a toy between the paws.
const TUSSLE: Seq = &[(Key::BellyUp, 0.35), (Key::Lie, 0.25), (Key::BellyUp, 0.3), (Key::Shake0, 0.15), (Key::BellyUp, 0.35), (Key::Lie, 0.2)];
/// Growling at each other, ready to pounce.
const GROWL: Seq = &[(Key::Angry, 0.45), (Key::Shake0, 0.08), (Key::Angry, 0.3), (Key::Shake1, 0.08), (Key::Crouch, 0.3)];
const GROWL_TIME: f32 = 2.4;
/// Same on both computers, so two pets of a room stop together.
const FIGHT_TIME: f32 = 5.0;
/// The tumble of a fight.
const SCUFFLE: Seq = &[(Key::Shake0, 0.1), (Key::Air, 0.14), (Key::Shake1, 0.1), (Key::Crouch, 0.12), (Key::BellyUp, 0.16), (Key::Angry, 0.14)];
/// Cat sitting down to bat at the yarn with a paw.
const BAT: Seq = &[(Key::Sit, 0.25), (Key::Paw, 0.18), (Key::Sit, 0.15), (Key::Paw, 0.18), (Key::Sit, 0.2)];
/// Paws scrabbling at the ground.
const DIG: Seq = &[
    (Key::Eat0, 0.16),
    (Key::Paw, 0.16),
    (Key::Eat0, 0.16),
    (Key::Paw, 0.16),
    (Key::Eat1, 0.16),
    (Key::Paw, 0.16),
    (Key::Eat0, 0.16),
    (Key::Paw, 0.16),
    (Key::Alert, 0.4),
];
/// Chewing on something in front of it.
const CHEW: Seq = &[(Key::Eat0, 0.18), (Key::Eat1, 0.18), (Key::Eat0, 0.18), (Key::Eat1, 0.18), (Key::Eat0, 0.18), (Key::Happy, 0.4)];
const SNIFF: Seq = &[(Key::Eat1, 0.6), (Key::Happy, 0.5), (Key::Eat1, 0.4), (Key::Tail, 0.6)];
const CHAT: Seq = &[(Key::Wave0, 0.3), (Key::Wave1, 0.3), (Key::Happy, 0.6), (Key::Nod, 0.5), (Key::Stand, 0.4)];
const ARGUE: Seq = &[(Key::Angry, 0.5), (Key::Wave0, 0.25), (Key::Angry, 0.4), (Key::Wave1, 0.25), (Key::Pose, 0.5)];
const STROKE: Seq = &[(Key::Squat, 0.4), (Key::Reach, 0.7), (Key::Nod, 0.3), (Key::Reach, 0.7), (Key::Happy, 0.6)];
const SCATTER: Seq = &[(Key::Squat, 0.35), (Key::ArmsUp, 0.3), (Key::Squat, 0.35), (Key::ArmsUp, 0.3), (Key::Happy, 0.8)];
const HUG: Seq = &[(Key::Shy, 1.4), (Key::Happy, 0.8), (Key::Shy, 1.2)];
const KISS: Seq = &[(Key::Tilt, 0.3), (Key::Nod, 1.1), (Key::Happy, 0.9)];
const KISSED: Seq = &[(Key::Blink, 0.3), (Key::Shy, 1.6), (Key::Happy, 0.6)];
const MAKE_UP: Seq = &[(Key::Shy, 1.0), (Key::Happy, 1.0)];
const PRIMP: Seq = &[(Key::Comb, 1.2), (Key::Pose, 0.8), (Key::Selfie, 1.0), (Key::Tilt, 0.6), (Key::Comb, 0.8), (Key::Shy, 0.6)];
const SHOP: Seq = &[(Key::Tilt, 0.8), (Key::Pose, 0.7), (Key::Nod, 0.5), (Key::Happy, 0.8)];
const CHIN: Seq = &[(Key::Happy, 0.8), (Key::SitBlink, 1.2), (Key::Happy, 0.5)];
const UNCOMFY: Seq = &[(Key::Sad, 0.8), (Key::Shake0, 0.12), (Key::Shake1, 0.12), (Key::Shake0, 0.12), (Key::Paw, 0.5), (Key::Sad, 0.6)];
const SCRATCH_LITTER: Seq = &[(Key::Paw, 0.18), (Key::Crouch, 0.18), (Key::Paw, 0.18), (Key::Crouch, 0.18), (Key::Paw, 0.18), (Key::Stand, 0.2)];
const WAKE_HUMAN: Seq = &[(Key::SitBack, 0.6), (Key::Sit, 0.3), (Key::RubEyes, 0.8), (Key::Yawn, 1.0), (Key::Stretch, 0.9), (Key::Stand, 0.3)];
const WAKE_ANIMAL: Seq = &[(Key::CurlBreath, 0.5), (Key::LoafBlink, 0.5), (Key::Yawn, 0.9), (Key::Stretch, 1.0), (Key::Sit, 0.4)];
const SHAKE: Seq = &[(Key::Shake0, 0.1), (Key::Shake1, 0.1), (Key::Shake0, 0.1), (Key::Shake1, 0.1), (Key::Shake0, 0.1), (Key::Shake1, 0.1), (Key::Stand, 0.2)];

#[derive(Clone, Copy)]
pub struct Ground {
    pub hwnd: usize,
    pub left: i32,
    pub right: i32,
    pub y: i32,
    win_left: i32,
    win_top: i32,
    /// Placed by the user at an arbitrary spot (on a window or the desktop), not a real edge.
    perch: bool,
}

pub struct Particle {
    pub glyph: Glyph,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    /// Held in the hand: only shown while the pose holds it (see `holds`).
    held: bool,
}

#[derive(Clone, Copy)]
pub struct Input {
    pub cursor: (f32, f32),
    pub hover: bool,
    /// A mouse button is held: never grab the cursor then (the user may be dragging).
    pub buttons: bool,
    /// The cursor smells of poop (flies around it).
    pub stinky: bool,
    /// Local late-night hours (pets get sleepy).
    pub night: bool,
    /// Within the user's chosen sleeping hours.
    pub bedtime: bool,
    /// The user just came back to the computer after being away.
    pub back: bool,
}

struct Press {
    start: (f32, f32),
    off: (f32, f32),
}

pub struct Pet {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub facing: f32,
    /// Body turn for 3D figures: 0 = facing right, PI = facing left, PI/2 = facing the viewer.
    pub yaw: f32,
    /// Extra turn from the user spinning the pet with the mouse wheel; eases back to 0.
    spin: f32,
    spin_hold: f32,
    /// The 3D body is still turning toward its target yaw (needs smooth frames).
    turning: bool,
    pub mode: Mode,
    timer: f32,
    anim: f32,
    ground: Option<Ground>,
    blink: f32,
    tail: f32,
    tail_on: bool,
    pub particles: Vec<Particle>,
    emit: f32,
    mood_fx: f32,
    hover: f32,
    scared: bool,
    happy_landing: bool,
    press: Option<Press>,
    samples: Vec<(f64, f32, f32)>,
    last_cursor: (f32, f32),
    still_t: f32,
    chase_cd: f32,
    play_cd: f32,
    beg_cd: f32,
    /// Until the pet may go and sit in a corner again, and why it sits there now.
    corner_cd: f32,
    corner_sad: bool,
    /// Sent to the corner by the user: sits there content, swinging its legs.
    corner_chill: bool,
    /// On its way to a screen corner for "Ngồi góc": jumps down off windows and walks to the
    /// nearer end of the screen floor (or, roaming, to a bottom corner of the screen).
    corner_hunt: bool,
    /// How it sits in `Mode::Sit` (one of `SIT_STYLES`): upright, or a relaxed sit.
    sit_style: Key,
    /// Seconds it stands still during a stroll with an animal.
    pause_t: f32,
    steal_cd: f32,
    hunt_after_alert: bool,
    swat_moving: bool,
    /// Begging: walking over to pick up its bowl.
    fetching: bool,
    /// Walks low to the ground (crawling).
    crawl: bool,
    /// Turning somersaults in the air.
    flipping: bool,
    /// Seconds until it needs a wee.
    pee_t: f32,
    /// Peed this time already.
    peed: bool,
    /// A big trick the app should show (taken by the app).
    pub stunt: Option<Stunt>,
    stunt_cd: f32,
    /// The pending trick was asked for by the user (held out until asked again).
    pub stunt_user: bool,
    /// A screen element the user had the pet pick up (carried until dropped or thrown).
    pub held: Option<u32>,
    /// Knocked away by another pet: the direction it flies, so it rolls that way on landing.
    knock: f32,
    /// Rolling because it was knocked over (it gets up cross, not happy).
    dazed: bool,
    pending_poop: bool,
    user_idle: f32,
    pub chase_enabled: bool,
    /// A cat keeps to the mouse pointer: runs after it and naps beside it when it rests.
    pub follow_cursor: bool,
    pub steal_enabled: bool,
    /// Asks the app to rescan windows now (e.g. its ground just vanished).
    pub want_refresh: bool,
    pub half_w: f32,
    body_h: f32,
    /// Size of the climbing frame on screen.
    climb_w: f32,
    climb_h: f32,
    wall: Option<Wall>,
    /// -1 = up, +1 = down
    climb_dir: f32,
    climb_pause: f32,
    climb_moving: bool,
    /// Wall the pet is walking to in order to climb it.
    climb_goal: Option<Wall>,
    /// Seconds left before a user-placed pet leaves its spot by itself.
    perch_t: f32,
    game: PetCmd,
    /// Victory hops left after winning a game.
    cheer_hops: u8,

    pub needs: Needs,
    /// Human (works, uses the WC) or animal (poops, the user cleans up).
    pub human: bool,
    /// The built-in animal it is (chooses its toys).
    pub species: Species,
    /// The second pet: no needs, menus or furniture, just company for the main pet.
    pub companion: bool,
    /// The other pet, when there is one (updated by the app every tick).
    pub buddy: Option<Buddy>,
    social: Social,
    /// Seconds left of rolling about with the toy.
    tussle: f32,
    tussle_cd: f32,
    /// Free-roam mode: no gravity, the pet walks anywhere on the screen along curved paths.
    pub roam: bool,
    /// Work area the pet roams in: left, top, right, bottom.
    pub roam_area: [f32; 4],
    path: Option<RoamPath>,
    /// Direction of travel while roaming (yaw), so the 3D figure faces where it goes.
    roam_yaw: Option<f32>,
    /// Wants to kick the other pet's toy this way (the app applies it to that toy).
    pub want_kick: Option<f32>,
    toy_cd: f32,
    /// Seconds of carrying the pointer left (kept while chasing it back).
    carry_left: f32,
    /// Where a walk with the other one is headed.
    stroll_to: (f32, f32),
    /// Seconds left of carrying shopping bags.
    pub bags_t: f32,
    /// Muddy paw prints left to leave after digging or stepping into a hole.
    pub muddy: u8,
    /// Where the last paw print was left (or the walk started), to space and aim the next one.
    print_from: (f32, f32),
    print_foot: bool,
    /// Dog fetch: 0 off, 1 carrying the ball to the cursor, 2 waiting for the next throw.
    fetch: u8,
    fetch_t: f32,

    pub activity: Activity,
    /// The user told it to do this (activity or pose): it keeps at it until the job is done
    /// or it is carried off.
    pub ordered: bool,
    /// The pose it was told to hold.
    order_mode: Mode,
    act_t: f32,
    act_cd: f32,
    pounce: (f32, f32),
    caught: bool,
    coin_t: f32,
    stop_work: bool,
    target: Option<u32>,
    /// Asks the app to scan the screen for text/icons to play with.
    pub want_scan: bool,
    pub mischief_enabled: bool,
    mischief_cd: f32,
    mis_kind: MisKind,

    pub brain: Brain,
    /// Sounds requested this tick (the app plays them if sound is on).
    pub sounds: Vec<Sfx>,
    /// Pose at the last sound cue, to sound a pose once when it starts.
    cue_key: Key,
    seq: Seq,
    seq_loop: bool,
    after_act: AfterAct,
    /// Dots drawn below the feet (sitting in furniture); animated toward `sink_to`.
    sink: f32,
    sink_to: f32,
    phase: u8,
    phase_t: f32,
    /// Activity-specific sub-action.
    sub: u8,
    /// Seconds left in the main part of an activity.
    left: f32,
    score: i32,
    liked: bool,
    ex: Exercise,
    ball_kind: BallKind,
    pub play_kind: PlayKind,
    /// Screen x of the movie theater while it is open on screen.
    pub movie: Option<f32>,
    /// Its home on the desktop: where it sleeps, (x, floor y).
    pub home: Option<(f32, f32)>,
    /// Ledges of its play tower, bottom to top, (x, y) of each.
    pub gym: Vec<(f32, f32)>,
    /// Next ledge of the tower to jump onto.
    gym_i: usize,
    /// Walking speed factor for this stroll (>1.6 = running).
    pace: f32,
    /// Seconds spent chasing / carrying the cursor in this bout.
    cursor_play: f32,
    cursor_cd: f32,
    react_cd: f32,
    interact_t: f32,
    /// Rises with every click and fades; high = the pet feels teased.
    tease: f32,
    /// Cursor travel while stroking the pet.
    stroke: f32,
    /// Seconds left of "being petted" (keeps the petting sound looping while the hand moves).
    petting: f32,
    /// Seconds of stroking built up toward a laughing fit.
    tickle: f32,
    /// Seconds the laughing fit has gone on; None when not laughing.
    fit: Option<f32>,
    laugh_t: f32,
    /// Seconds until the next sneeze or cough (people).
    sneeze_cd: f32,
    /// Seconds a person has been on their feet; they only sit down once it passes `stand_need`.
    stand_t: f32,
    stand_need: f32,
    dream_t: f32,
    dream_cd: f32,
    dream_kind: usize,
    /// Back-and-forth shakes counted while carried; drains away over time.
    shake: f32,
    shake_sign: [f32; 2],
    shake_run: [f32; 2],
    /// Stars circle the head while this runs.
    dizzy_t: f32,
    /// Wait before the next show of fondness (or coldness) near the cursor.
    fond_cd: f32,
    /// Seconds before a person may hum or whistle to itself again.
    hum_cd: f32,
    /// The music playing on the computer, set by the app every tick.
    pub music: Option<Beat>,
    /// Style danced to without music (an ordered dance), and seconds before dancing again.
    own_groove: Groove,
    dance_cd: f32,
    /// Pose of this beat, beats danced, where in the beat it was last tick.
    dance_key: Option<Key>,
    beat_n: u32,
    beat_phase: f32,
    dance_move: usize,
    /// Seconds danced, and of silence since the music stopped.
    dance_t: f32,
    quiet_t: f32,
    dance_said: bool,
    /// After a shaking: 1 dizzy, 2 sick, played once it is back on its feet.
    sick: u8,
    step_t: f32,
    waking: bool,
    wake_req: bool,
    scrubbing: bool,
    bath_progress: f32,
    last_scrub: (f32, f32),

    /// Things the pet wants to say this tick (the app turns them into speech bubbles).
    pub says: Vec<Topic>,
    eyes: (f32, f32, f32),
    pub female: bool,
    /// May change clothes by itself.
    pub auto_outfit: bool,
    /// Asks the app for a new outfit.
    pub want_dress: bool,
    /// 0 calm, 1 normal, 2 lively.
    pub autonomy: u32,
    /// The user steers the pet: it stays put and only does what it is told.
    pub manual: bool,
    /// 0 never sad when left alone, 1 sad only, 2 may cry.
    pub sadness: u32,
    talk_t: f32,
    think_t: f32,
    feel_anim: FeelAnim,
    /// Deepest loneliness stage reached since the user last showed up.
    lonely_peak: u8,
    reunion: bool,
    /// The welcome-back has been said; the run-over still waits for the pet to be free to move.
    reunion_hi: bool,
    cry_cd: f32,
    bedtime: bool,
    /// Seconds it stays up half asleep after being woken at night.
    groggy: f32,
}

impl Pet {
    pub fn new(x: f32, y: f32) -> Self {
        Pet {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            facing: 1.0,
            yaw: 0.85,
            spin: 0.0,
            spin_hold: 0.0,
            turning: false,
            mode: Mode::Air,
            timer: 0.0,
            anim: 0.0,
            ground: None,
            blink: 3.0,
            tail: 1.0,
            tail_on: false,
            particles: Vec::new(),
            emit: 0.0,
            mood_fx: 3.0,
            hover: 0.0,
            scared: false,
            happy_landing: false,
            press: None,
            samples: Vec::new(),
            last_cursor: (x, y),
            still_t: 0.0,
            chase_cd: 3.0,
            play_cd: 10.0,
            beg_cd: 15.0,
            corner_cd: 120.0,
            corner_sad: false,
            corner_chill: false,
            corner_hunt: false,
            sit_style: Key::Sit,
            pause_t: 0.0,
            steal_cd: 30.0,
            hunt_after_alert: false,
            swat_moving: false,
            fetching: false,
            crawl: false,
            flipping: false,
            pee_t: 1500.0,
            peed: false,
            stunt: None,
            stunt_cd: 300.0,
            stunt_user: false,
            held: None,
            knock: 0.0,
            dazed: false,
            pending_poop: false,
            user_idle: 0.0,
            chase_enabled: true,
            follow_cursor: false,
            steal_enabled: true,
            want_refresh: false,
            half_w: 30.0,
            body_h: 60.0,
            climb_w: 60.0,
            climb_h: 60.0,
            wall: None,
            climb_dir: -1.0,
            climb_pause: 0.0,
            climb_moving: false,
            climb_goal: None,
            perch_t: 0.0,
            game: PetCmd::default(),
            cheer_hops: 0,
            needs: Needs::new(),
            human: false,
            species: Species::Cat,
            companion: false,
            buddy: None,
            social: Social::Greet,
            tussle: 0.0,
            tussle_cd: 0.0,
            roam: false,
            roam_area: [0.0, 0.0, 1920.0, 1040.0],
            path: None,
            roam_yaw: None,
            want_kick: None,
            toy_cd: 0.0,
            muddy: 0,
            print_from: (0.0, 0.0),
            carry_left: 0.0,
            stroll_to: (0.0, 0.0),
            bags_t: 0.0,
            print_foot: false,
            fetch: 0,
            fetch_t: 0.0,
            activity: Activity::None,
            ordered: false,
            order_mode: Mode::Idle,
            act_t: 0.0,
            act_cd: 0.0,
            pounce: (0.0, 0.0),
            caught: false,
            coin_t: COIN_EVERY,
            stop_work: false,
            target: None,
            want_scan: false,
            mischief_enabled: true,
            mischief_cd: 20.0,
            mis_kind: MisKind::Toss,
            brain: Brain::new(Personality::Playful, 80.0, 50.0),
            sounds: Vec::new(),
            cue_key: Key::Stand,
            seq: &[],
            seq_loop: false,
            after_act: AfterAct::Idle,
            sink: 0.0,
            sink_to: 0.0,
            phase: PH_GO,
            phase_t: 0.0,
            sub: 0,
            left: 0.0,
            score: 0,
            liked: true,
            ex: Exercise::Yoga,
            ball_kind: BallKind::Ball,
            play_kind: PlayKind::WatchCursor,
            movie: None,
            home: None,
            gym: Vec::new(),
            gym_i: 0,
            pace: 1.0,
            cursor_play: 0.0,
            cursor_cd: 20.0,
            react_cd: 0.0,
            interact_t: 0.0,
            tease: 0.0,
            stroke: 0.0,
            petting: 0.0,
            tickle: 0.0,
            fit: None,
            laugh_t: 0.0,
            sneeze_cd: 150.0,
            stand_t: 0.0,
            stand_need: 60.0,
            dream_t: 0.0,
            dream_cd: 10.0,
            dream_kind: 0,
            shake: 0.0,
            shake_sign: [0.0; 2],
            shake_run: [0.0; 2],
            dizzy_t: 0.0,
            fond_cd: 10.0,
            hum_cd: 0.0,
            music: None,
            own_groove: Groove::Dance,
            dance_cd: 0.0,
            dance_key: None,
            beat_n: 0,
            beat_phase: 0.0,
            dance_move: 0,
            dance_t: 0.0,
            quiet_t: 0.0,
            dance_said: false,
            sick: 0,
            step_t: 0.0,
            waking: false,
            wake_req: false,
            scrubbing: false,
            bath_progress: 0.0,
            last_scrub: (0.0, 0.0),
            says: Vec::new(),
            eyes: (0.0, 8.0, 20.0),
            female: false,
            auto_outfit: false,
            want_dress: false,
            autonomy: 1,
            manual: false,
            sadness: 2,
            talk_t: 0.0,
            think_t: 0.0,
            feel_anim: FeelAnim::None,
            lonely_peak: 0,
            reunion: false,
            reunion_hi: false,
            cry_cd: 0.0,
            bedtime: false,
            groggy: 0.0,
        }
    }

    pub fn set_body(&mut self, w: f32, h: f32) {
        self.half_w = w / 2.0;
        self.body_h = h;
    }

    /// Particle units (screen px per glyph dot), the same rule the character uses.
    fn ps(&self) -> f32 {
        ((self.body_h as usize / 18).clamp(2, 5)) as f32
    }

    /// A tear running down from one eye.
    fn tear(&mut self, rng: &mut Rng) {
        let ps = self.ps();
        let (cx, gap, ey) = self.eyes;
        let x = (cx * self.facing + rng.sign() * gap) / ps;
        self.spawn(Glyph::Tear, x, ey / ps + 1.0, 0.0, 10.0, 0.7);
    }

    /// Eye position of the character (see `Character::eyes`).
    pub fn set_eyes(&mut self, e: (f32, f32, f32)) {
        self.eyes = e;
    }

    pub fn info(&self) -> PetInfo {
        PetInfo { x: self.x, y: self.y, body_h: self.body_h, half_w: self.half_w, facing: self.facing }
    }

    /// Puts the pet straight onto a surface (minigame court).
    pub fn put_on(&mut self, s: Surface, x: f32) {
        self.x = x;
        if !self.land_on(s) {
            self.y = s.y as f32;
        }
        self.set_mode(Mode::Idle, 0.5);
    }

    /// Orders from the running minigame for this tick.
    pub fn game_cmd(&mut self, cmd: PetCmd, rng: &mut Rng) {
        if let Some(happy) = cmd.finish {
            if self.mode == Mode::Hidden {
                self.set_mode(Mode::Idle, 0.1);
            }
            self.activity = Activity::None;
            self.game = PetCmd::default();
            self.say(if happy { Topic::GameWin } else { Topic::GameLose });
            if happy && self.human {
                self.sfx(Sfx::Clap);
            }
            // Coins for playing: more for winning.
            self.needs.coins += if happy { 10 } else { 2 };
            self.sfx(Sfx::Coin);
            if happy {
                self.needs.bump(10.0);
                self.cheer_hops = 3;
                self.hearts(3, rng);
                self.sparkles(rng);
                if self.ground.is_some() {
                    self.fall_keep(0.0, -430.0);
                    self.happy_landing = true;
                }
            } else {
                self.needs.bump(-3.0);
                self.set_mode(Mode::Sulk, 4.0);
            }
            return;
        }
        let swing = self.game.swing || cmd.swing;
        self.game = cmd;
        self.game.swing = swing;
    }

    pub fn set_climb_size(&mut self, w: f32, h: f32) {
        self.climb_w = w;
        self.climb_h = h;
    }

    pub fn body_h(&self) -> f32 {
        self.body_h
    }

    pub fn ground(&self) -> Option<Ground> {
        self.ground
    }

    pub fn visible(&self) -> bool {
        self.mode != Mode::Hidden
    }

    fn walk_speed(&self) -> f32 {
        // Hungry pets drag their feet.
        let k = if self.needs.beggar() || self.groggy > 0.0 { 0.45 } else if self.needs.hungry() { 0.65 } else { 1.0 };
        (self.body_h * 0.9).clamp(45.0, 110.0) * k * self.age_pace()
    }
    fn run_speed(&self) -> f32 {
        (self.body_h * 3.5).clamp(200.0, 420.0) * self.age_pace()
    }
    /// Old pets shuffle along, babies toddle.
    fn age_pace(&self) -> f32 {
        match self.brain.stage {
            crate::life::Stage::Baby => 0.8,
            crate::life::Stage::Elder => 0.6,
            _ => 1.0,
        }
    }

    fn touched(&mut self) {
        self.user_idle = 0.0;
        if self.lonely_peak >= 2 {
            self.reunion = true;
        }
        self.lonely_peak = 0;
    }

    /// Queues a line for a speech bubble.
    fn say(&mut self, t: Topic) {
        if self.says.len() < 3 {
            self.says.push(t);
        }
    }

    /// Loneliness stage from how long the user has left the pet alone:
    /// 0 fine, 1 waiting, 2 bored, 3 lonely, 4 crying.
    fn lonely_stage(&self) -> u8 {
        if self.sadness == 0 {
            return 0;
        }
        let stage = match self.user_idle {
            t if t < 480.0 => 0,
            t if t < 900.0 => 1,
            t if t < 1500.0 => 2,
            t if t < 2100.0 => 3,
            _ => 4,
        };
        if self.sadness == 1 { stage.min(3) } else { stage }
    }

    /// The user complimented the pet or said they love it.
    pub fn praised(&mut self, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.touched();
        self.brain.feel(Feel::Praised);
        self.needs.bump(6.0);
        self.hearts(3, rng);
        self.sfx(Sfx::Happy);
        if self.activity == Activity::None && self.ground.is_some() && self.calm_for_talk() {
            self.play(SHY, false, 0.0);
            self.feel_anim = FeelAnim::Shy;
        }
        let _ = (props, mis);
    }

    /// The user said something mean.
    pub fn insulted(&mut self) {
        self.touched();
        self.brain.feel(Feel::Insulted);
        self.needs.bump(-5.0);
        self.sfx(Sfx::Sob);
        if self.activity == Activity::None && self.ground.is_some() && self.calm_for_talk() {
            self.play(if self.human { LONELY_HUMAN } else { LONELY }, false, 0.0);
            self.feel_anim = FeelAnim::Sad;
        }
    }

    /// Standing around (so a talking or feeling animation may take over).
    fn calm_for_talk(&self) -> bool {
        matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Sit | Mode::Loaf | Mode::Lie | Mode::Groom | Mode::Happy | Mode::Act)
            || (self.mode == Mode::Corner && (self.corner_sad || self.corner_chill))
    }

    /// A speech bubble is up for `secs`: the pet faces the user and talks.
    pub fn talking(&mut self, secs: f32) {
        self.talk_t = secs;
        if self.activity == Activity::None && self.ground.is_some() && matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Sit | Mode::Loaf) {
            self.play(TALK, true, secs.min(4.0));
        }
    }

    /// Looking something up: hand on the chin.
    pub fn thinking(&mut self) {
        self.think_t = 2.5;
        self.spawn(Glyph::Question, -2.0, -8.0, 0.0, -2.0, 2.0);
        if self.activity == Activity::None && self.ground.is_some() && self.calm_for_talk() {
            self.play(THINK, true, 2.5);
        }
    }

    /// Waves hello (right after the pet is created).
    pub fn greet(&mut self) {
        self.voice();
        self.interact_t = 2.0;
        self.play(GREET, false, 0.0);
    }

    /// Sparkles around the pet (new clothes).
    pub fn sparkle(&mut self) {
        let mut rng = Rng::new();
        self.sparkles(&mut rng);
    }

    /// The user chatted: counts as attention.
    pub fn chatted(&mut self) {
        self.touched();
        self.brain.feel(Feel::Petted);
    }

    /// Walks to the dressing table (women) or tidies up on the spot (men).
    pub fn start_beauty(&mut self, props: &mut Props, mis: &mut Mischief) {
        if self.female {
            self.begin_activity(Activity::Beauty, props, mis);
        } else if self.ground.is_some() {
            self.end_activity(props, mis);
            self.hold(Glyph::Comb, human::COMB_AT.0, human::COMB_AT.1, 1.0);
            self.play(GROOM, false, 0.0);
            if self.auto_outfit {
                self.want_dress = true;
            }
        }
    }

    /// Drops the pet from the top of the screen at x.
    pub fn summon(&mut self, x: f32, top: f32) {
        self.x = x;
        self.y = top + self.body_h + 4.0;
        self.sink = 0.0;
        self.sink_to = 0.0;
        self.fall(0.0, 0.0);
    }

    /// Pose command from the menu: sit / lie / nap on the spot.
    pub fn command_pose(&mut self, m: Mode, props: &mut Props, mis: &mut Mischief) {
        // Asked to sit while sitting: the next way of sitting.
        if m == Mode::Sit && self.mode == Mode::Sit && self.activity == Activity::None {
            self.touched();
            let i = SIT_STYLES.iter().position(|&k| k == self.sit_style).unwrap_or(0);
            self.sit_style = SIT_STYLES[(i + 1) % SIT_STYLES.len()];
            self.timer = self.timer.max(20.0);
            return;
        }
        self.touched();
        self.end_activity(props, mis);
        if self.ground.is_some() {
            let t = if m == Mode::Sleep { 40.0 } else { 20.0 };
            // The user asked for it: sits even when not tired of standing.
            if m == Mode::Sit {
                self.stand_t = self.stand_t.max(self.stand_need);
            }
            self.set_mode(m, t);
        }
    }

    /// Menu "Chạy": a short sprint toward the far end of what it stands on.
    pub fn command_run(&mut self, props: &mut Props, mis: &mut Mischief) {
        self.touched();
        self.end_activity(props, mis);
        let Some(g) = self.ground else { return };
        if !self.roam {
            self.facing = if self.x - g.left as f32 > g.right as f32 - self.x { -1.0 } else { 1.0 };
        }
        self.set_mode(Mode::Walk, 2.5);
        self.pace = 2.6;
        self.crawl = false;
    }

    /// Menu poses held for a while: sprawled out, begging, the back turned (standing, and sitting
    /// when asked again).
    pub fn command_hold(&mut self, k: Key, props: &mut Props, mis: &mut Mischief) {
        let turned = self.mode == Mode::Act && self.seq == BACK;
        self.touched();
        self.end_activity(props, mis);
        if self.ground.is_none() {
            return;
        }
        let seq: Seq = match k {
            Key::Sprawl => SPRAWL,
            Key::Beg => PLEAD,
            _ if turned => BACK_SIT,
            _ => BACK,
        };
        self.play(seq, true, 15.0);
    }

    /// Menu "Ngồi góc": finds the nearest screen corner and sits there swinging its legs.
    pub fn command_corner(&mut self, props: &mut Props, mis: &mut Mischief) {
        self.touched();
        self.end_activity(props, mis);
        if self.ground.is_some() {
            self.corner_sad = false;
            self.corner_chill = true;
            self.set_mode(Mode::Corner, 40.0);
            self.corner_hunt = true;
            if self.roam {
                let [l, _, r, b] = self.roam_area;
                let x = if self.x - l <= r - self.x { l } else { r };
                self.start_path(x, b);
            }
        }
    }

    fn steerable(&self) -> bool {
        self.ground.is_some() && self.activity == Activity::None && (self.calm() || matches!(self.mode, Mode::Happy | Mode::Sleep))
    }

    /// A prank another user in the room asked for: 0 snatch the cursor, 1 mess with the screen,
    /// 2 chase the cursor, 3 cover the screen with a giant hand, 4 throw a poop at it.
    pub fn prank(&mut self, kind: u8, props: &mut Props, mis: &mut Mischief) {
        if self.ground.is_none() || matches!(self.mode, Mode::Drag | Mode::Air | Mode::Hidden) {
            return;
        }
        self.touched();
        self.end_activity(props, mis);
        match kind {
            0 => {
                self.cursor_cd = 0.0;
                self.start_play(PlayKind::CarryCursor, props, mis);
            }
            1 => {
                self.mischief_cd = 30.0;
                self.want_scan = true;
                self.set_mode(Mode::Sit, 1.0);
            }
            3 => self.stunt = Some(Stunt::Cover),
            4 => self.stunt = Some(Stunt::Throw),
            _ => {
                self.cursor_cd = 0.0;
                self.chase_cd = 3.0;
                self.set_mode(Mode::Chase, 5.0);
            }
        }
    }

    /// Manual mode: walks this way while the user holds the arrow button.
    pub fn steer_walk(&mut self, dir: f32) {
        if !self.steerable() {
            return;
        }
        self.touched();
        self.facing = dir.signum();
        if self.mode == Mode::Walk {
            self.timer = 0.3;
        } else {
            self.set_mode(Mode::Walk, 0.3);
        }
        self.pace = 1.3;
    }

    /// Steering in any direction: while steered by hand the pet moves freely over the screen,
    /// `reach` px per call. Without free movement, up jumps and sideways walks.
    pub fn steer_step(&mut self, dx: f32, dy: f32, reach: f32) {
        if !self.roam {
            if dx != 0.0 {
                self.steer_walk(dx);
            } else if dy < 0.0 && self.crawl {
                // Up from crawling: stands up again.
                self.touched();
                self.crawl = false;
            } else if dy < 0.0 {
                self.steer_jump();
            } else if dy > 0.0 && self.steerable() && self.ground.is_some() {
                // Down: gets low and crawls when walked; down again sits.
                self.touched();
                if self.crawl {
                    self.steer_down();
                } else {
                    if self.mode != Mode::Walk {
                        self.set_mode(Mode::Idle, 30.0);
                    }
                    self.crawl = true;
                }
            }
            return;
        }
        if !self.steerable() {
            return;
        }
        self.touched();
        let [l, t, r, b] = self.roam_area;
        let tx = (self.x + dx * reach).clamp(l + self.half_w, (r - self.half_w).max(l + self.half_w));
        let ty = (self.y + dy * reach).clamp(t + self.body_h, b.max(t + self.body_h));
        let dist = (tx - self.x).hypot(ty - self.y);
        if dist < 2.0 {
            return;
        }
        if dx != 0.0 {
            self.facing = dx.signum();
        }
        let mid = ((self.x + tx) / 2.0, (self.y + ty) / 2.0);
        self.path = Some(RoamPath { a: (self.x, self.y), c: mid, b: (tx, ty), t: 0.0, len: dist });
        self.pace = 1.3;
        if self.mode != Mode::Walk {
            self.set_mode(Mode::Walk, 60.0);
        }
    }

    /// Back to normal gravity after free steering (lands on the nearest surface below).
    pub fn let_go(&mut self) {
        if !self.roam && self.ground.is_some_and(|g| g.hwnd == 0) && matches!(self.mode, Mode::Idle | Mode::Sit | Mode::Lie | Mode::Loaf | Mode::Walk | Mode::Happy) {
            self.path = None;
            self.roam_yaw = None;
            self.fall(0.0, 0.0);
        }
    }

    /// Manual mode: a jump, forward when walking. With free movement there is no gravity,
    /// so it hops for joy in place.
    pub fn steer_jump(&mut self) {
        // Jump again in the air: a somersault.
        if self.mode == Mode::Air && !self.flipping && !self.scared && self.activity == Activity::None {
            self.touched();
            self.flipping = true;
            self.anim = 0.0;
            self.vy = self.vy.min(-260.0);
            return;
        }
        if !self.steerable() {
            return;
        }
        self.touched();
        if self.roam {
            self.path = None;
            self.set_mode(Mode::Happy, 1.0);
            return;
        }
        let vx = if self.mode == Mode::Walk { self.facing * 180.0 } else { 0.0 };
        self.fall(vx, -480.0);
    }

    /// Asks the app for a big trick (menu or another user); ignored while busy.
    pub fn want_stunt(&mut self, st: Stunt, props: &mut Props, mis: &mut Mischief) {
        if self.ground.is_none() || matches!(self.mode, Mode::Drag | Mode::Air | Mode::Hidden) {
            return;
        }
        self.touched();
        if self.mode != Mode::Act {
            self.end_activity(props, mis);
        }
        self.stunt = Some(st);
        self.stunt_user = true;
    }

    /// The big trick is over: the pet drops its pose.
    pub fn stunt_over(&mut self) {
        if self.mode == Mode::Act {
            self.set_mode(Mode::Idle, 1.0);
        }
    }

    /// The app is showing a big trick: the pet faces it (`toward` the screen side, +1 right)
    /// and holds the pose.
    /// `hold`: seconds the pose is kept (looped) for a long held trick.
    pub fn act_stunt(&mut self, st: Stunt, toward: f32, hold: f32) {
        self.facing = toward.signum();
        self.path = None;
        let seq = match (st, self.human) {
            (Stunt::Cover, false) => HOLD_OUT_PAW,
            (Stunt::Cover, true) => HOLD_OUT_ARMS,
            (Stunt::Flowers, false) => GIVE_PAW,
            (Stunt::Flowers, true) => HOLD_OUT_ARMS,
            (Stunt::Throw, false) => THROW_PAW,
            (Stunt::Throw, true) => THROW_ARMS,
            (Stunt::Foot, true) => FOOT_ARMS,
            (Stunt::Foot, false) => FOOT_PAW,
            (_, true) => HOLD_OUT_ARMS,
            (_, false) => HOLD_OUT_PAW,
        };
        if st != Stunt::Throw {
            // Held until the giant limb is all the way back (`stunt_over`): only the reaching
            // pose, looped, with time to spare for reaching out and pulling back.
            self.play(&seq[..1], true, hold + 2.0);
        } else {
            self.play(seq, false, 0.0);
        }
        self.sfx(match st {
            Stunt::Throw if self.human => Sfx::Laugh,
            Stunt::Flowers if self.human => Sfx::Happy,
            Stunt::Cover | Stunt::Foot if self.human => Sfx::Laugh,
            Stunt::Bump if self.human => Sfx::Laugh,
            Stunt::Shush | Stunt::Point | Stunt::You | Stunt::Ok | Stunt::ThumbDown if self.human => Sfx::Hum,
            _ if self.human => Sfx::Happy,
            Stunt::Shush => Sfx::Purr,
            _ => Sfx::Play,
        });
    }

    /// Manual mode: gets down to crawl, or back up.
    pub fn steer_crawl(&mut self) {
        if !self.steerable() {
            return;
        }
        self.touched();
        if self.crawl {
            self.crawl = false;
        } else {
            if self.mode != Mode::Walk {
                self.set_mode(Mode::Idle, 30.0);
            }
            self.crawl = true;
        }
    }

    /// Manual mode: a jump with a somersault.
    pub fn steer_flip(&mut self) {
        if self.mode == Mode::Air {
            self.steer_jump();
            return;
        }
        if !self.steerable() || self.roam {
            return;
        }
        self.touched();
        let vx = if self.mode == Mode::Walk { self.facing * 160.0 } else { 0.0 };
        self.fall(vx, -560.0);
        self.flipping = true;
    }

    /// Manual mode: a punch (or a kick) straight ahead. False while it cannot.
    pub fn strike(&mut self, kick: bool) -> bool {
        if self.ground.is_none() || self.activity != Activity::None || matches!(self.mode, Mode::Drag | Mode::Air | Mode::Hidden) {
            return false;
        }
        self.touched();
        self.path = None;
        self.crawl = false;
        self.play(if kick { KICK } else { PUNCH }, false, 0.0);
        self.sfx(Sfx::Swish);
        true
    }

    /// Where a punch or kick lands, screen px.
    pub fn strike_point(&self, kick: bool) -> (f32, f32) {
        let up = if kick { 0.25 } else { 0.6 };
        (self.x + self.facing * (self.half_w + 6.0), self.y - self.body_h * up)
    }

    /// Hit by another pet: knocked away, rolls over on landing, and is a bit put out.
    pub fn knocked(&mut self, dir: f32, props: &mut Props, mis: &mut Mischief) {
        if matches!(self.mode, Mode::Drag | Mode::Hidden) {
            return;
        }
        self.end_activity(props, mis);
        if let Some(id) = self.held.take() {
            mis.release(id, 0.0, 0.0);
        }
        self.facing = -dir;
        self.fall(dir * 520.0, -420.0);
        self.knock = dir;
        self.brain.like(-3.0);
        self.needs.bump(-5.0);
        self.sfx(if self.human { Sfx::Ouch } else { Sfx::Startle });
    }

    /// Manual mode: rolls over along the ground.
    pub fn steer_roll(&mut self) {
        if !self.steerable() || self.ground.is_none() {
            return;
        }
        self.touched();
        self.path = None;
        self.set_mode(Mode::Roll, 1.1);
    }

    /// Manual mode: sits, then lies down on the next press.
    pub fn steer_down(&mut self) {
        if !self.steerable() {
            return;
        }
        self.touched();
        let m = if self.mode == Mode::Sit { Mode::Lie } else { Mode::Sit };
        self.set_mode(m, 30.0);
    }

    /// The menu just opened: the pet sits and waits.
    pub fn attend(&mut self) {
        self.touched();
        if self.ground.is_some()
            && self.activity == Activity::None
            && matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Loaf | Mode::Lie | Mode::Groom)
        {
            self.set_mode(Mode::Sit, 6.0);
        }
    }

    /// Desired tick interval: sparse while still, dense while moving.
    pub fn interval(&self) -> f32 {
        if self.sink != self.sink_to || self.turning {
            return 1.0 / 30.0;
        }
        match self.mode {
            Mode::Sleep | Mode::Hidden => 0.2,
            Mode::Loaf | Mode::Sit | Mode::Lie | Mode::Sulk => 0.1,
            Mode::Corner if !self.swat_moving => 0.1,
            Mode::Idle | Mode::Happy | Mode::Alert | Mode::Groom | Mode::Eat | Mode::Poop | Mode::Pee | Mode::Act => {
                if self.scrubbing { 1.0 / 30.0 } else { 0.05 }
            }
            Mode::Walk | Mode::Work | Mode::Watch | Mode::Beg | Mode::Swat | Mode::Climb | Mode::Roll | Mode::Corner => 1.0 / 30.0,
            Mode::Chase | Mode::Air | Mode::Drag | Mode::Crouch | Mode::Kick | Mode::Carry | Mode::Hunt | Mode::Grab => {
                1.0 / 60.0
            }
        }
    }

    /// How far the pose turns toward the viewer from a side view (radians).
    fn view_angle(&self) -> f32 {
        match self.key() {
            Key::Climb0 | Key::Climb1 => 0.0,
            Key::Kneel => 0.35,
            Key::Back | Key::BackSit => -std::f32::consts::FRAC_PI_2,
            Key::Walk0 | Key::Walk1 | Key::Walk2 | Key::Walk3 | Key::Run0 | Key::Run1 | Key::Air | Key::Drag | Key::Crouch | Key::Eat0 | Key::Eat1 => 0.3,
            Key::Type0 | Key::Type1 | Key::Spoon | Key::Pad0 | Key::Pad1 | Key::Scrub0 | Key::Scrub1 | Key::Lift => 0.4,
            Key::Lie | Key::LieBlink | Key::Sleep | Key::Curl | Key::CurlBreath | Key::BellyUp | Key::Loaf | Key::LoafBlink | Key::Sprawl => 0.5,
            _ => 0.85,
        }
    }

    /// Turns the body smoothly toward its facing side, always through the side facing the viewer.
    fn turn_body(&mut self, dt: f32) {
        let a = self.view_angle();
        let mut target = if self.facing >= 0.0 { a } else { std::f32::consts::PI - a };
        let base = self.yaw - self.spin;
        if let Some(y) = self.roam_yaw {
            // Straight up or down the body would sit edge-on, where the smallest sideways wobble
            // flips the picture: it stays tilted toward the side it faces.
            const MAX_TILT: f32 = std::f32::consts::FRAC_PI_2 - 0.35;
            let tilt = y.sin().atan2(y.cos().abs()).clamp(-MAX_TILT, MAX_TILT);
            let y = if self.facing >= 0.0 { tilt } else { std::f32::consts::PI - tilt };
            // Nearest equivalent angle, so turning takes the short way round.
            target = base + (y - base + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        }
        let d = target - base;
        self.turning = d.abs() > 0.01 || (self.spin_hold <= 0.0 && self.spin.abs() > 0.01);
        let base = self.yaw - self.spin + d.clamp(-7.0 * dt, 7.0 * dt);
        self.spin_hold -= dt;
        if self.spin_hold <= 0.0 {
            // Whole turns look the same, so only the remainder is eased back.
            self.spin -= std::f32::consts::TAU * (self.spin / std::f32::consts::TAU).round();
            self.spin -= self.spin.clamp(-3.0 * dt, 3.0 * dt);
        }
        self.yaw = base + self.spin;
    }

    /// The continuous sound that fits right now: purring while petted, munching, snoring.
    pub fn loop_sfx(&self) -> Option<Sfx> {
        if !self.visible() {
            return None;
        }
        // A person in a laughing fit is heard laughing instead (see `laugh`).
        if self.petting > 0.0 && self.press.is_none() && !(self.human && self.fit.is_some()) {
            return Some(Sfx::Purr);
        }
        // Scuffling with the other pet: a running cat-fight soundtrack.
        if self.social() == Some(Social::Fight) && self.phase >= 2 {
            return Some(Sfx::Yowl);
        }
        match self.key() {
            Key::Type0 | Key::Type1 if self.human && self.activity == Activity::Work => Some(Sfx::Type),
            Key::Pad0 | Key::Pad1 if self.human && self.activity == Activity::Gaming => Some(Sfx::Type),
            _ if self.human && self.activity == Activity::Bath && !matches!(self.phase, PH_GO | PH_EXIT) => Some(Sfx::Shower),
            _ if self.human && self.activity == Activity::Exercise && self.phase == PH_MAIN && !matches!(self.ex, Exercise::Stretch | Exercise::Yoga) => Some(Sfx::Pant),
            Key::Eat0 | Key::Eat1 | Key::Spoon => Some(Sfx::Munch),
            Key::Sleep | Key::Curl | Key::CurlBreath => Some(Sfx::Snore),
            _ => None,
        }
    }

    /// Mouse wheel on the pet: turns it around to be seen from every side.
    pub fn spin_by(&mut self, a: f32) {
        self.spin = (self.spin + a).clamp(-std::f32::consts::TAU, std::f32::consts::TAU);
        self.spin_hold = 2.5;
        self.touched();
    }

    pub fn key(&self) -> Key {
        if let (Activity::Dance, Mode::Act, Some(k)) = (self.activity, self.mode, self.dance_key) {
            return k;
        }
        if self.astride() {
            return DANGLE[(self.anim * 2.2) as usize % 2];
        }
        let blink = self.blink < 0.15;
        let walk = WALK[(self.anim * 7.0 * self.pace.min(1.4)) as usize % 4];
        let run = RUN[(self.anim * 9.0) as usize % 2];
        match self.mode {
            Mode::Idle if self.crawl => Key::Crawl1,
            Mode::Walk | Mode::Carry if self.crawl => {
                if (self.anim * 4.0) as usize % 2 == 0 { Key::Crawl0 } else { Key::Crawl1 }
            }
            Mode::Roll => ROLL[(self.anim * 9.0) as usize % 4],
            Mode::Pee => Key::Pee,
            Mode::Idle => {
                if blink {
                    Key::Blink
                } else if self.tail_on {
                    Key::Tail
                } else {
                    Key::Stand
                }
            }
            Mode::Walk if self.pace > 1.6 => run,
            Mode::Walk | Mode::Carry => walk,
            Mode::Hunt if !self.swat_moving => Key::Angry,
            Mode::Chase | Mode::Hunt | Mode::Grab => run,
            // Begs sitting: swaying, now and then holding up a paw.
            Mode::Beg => {
                if self.timer > 0.0 && self.swat_moving {
                    walk
                } else if blink {
                    Key::SitBlink
                } else {
                    [Key::Sit, Key::SitSway0, Key::Beg, Key::Sit, Key::SitSway1, Key::Beg][(self.anim * 1.6) as usize % 6]
                }
            }
            Mode::Corner => {
                if self.swat_moving {
                    walk
                } else if self.corner_chill {
                    if blink { Key::SitBlink } else { DANGLE[(self.anim * 2.2) as usize % 2] }
                } else if self.corner_sad {
                    // Hunched, now and then wiping its eyes.
                    match (self.anim * 0.8) as usize % 8 {
                        5 => Key::Cry0,
                        6 => Key::Cry1,
                        // People hug a knee to their chest.
                        1..=3 if self.human => Key::SitKnee,
                        _ if blink => Key::SitBlink,
                        _ => Key::Sad,
                    }
                } else if self.human {
                    // Its back to the room: people stand there, arms at their sides.
                    Key::Back
                } else {
                    Key::BackSit
                }
            }
            Mode::Swat => {
                if self.swat_moving {
                    walk
                } else if (self.anim * 3.0) as usize % 2 == 0 {
                    Key::Paw
                } else {
                    Key::Crouch
                }
            }
            Mode::Loaf => {
                if blink { Key::LoafBlink } else { Key::Loaf }
            }
            Mode::Sit => {
                // Sways gently every few seconds.
                let t = self.anim % 7.0;
                if self.anim < SIT_DOWN_SECS {
                    Key::SitDown
                } else if self.sit_style != Key::Sit {
                    self.sit_style
                } else if self.at_ledge_end() {
                    DANGLE[(self.anim * 2.2) as usize % 2]
                } else if blink {
                    Key::SitBlink
                } else if (4.0..4.5).contains(&t) || (5.0..5.5).contains(&t) {
                    Key::SitSway0
                } else if (4.5..5.0).contains(&t) || (5.5..6.0).contains(&t) {
                    Key::SitSway1
                } else {
                    Key::Sit
                }
            }
            Mode::Lie => {
                if blink { Key::LieBlink } else { Key::Lie }
            }
            Mode::Groom => {
                if (self.anim * 2.5) as usize % 2 == 0 { Key::Paw } else { Key::SitBlink }
            }
            Mode::Eat => {
                if (self.anim * 3.0) as usize % 2 == 0 { Key::Eat0 } else { Key::Eat1 }
            }
            Mode::Work => {
                if self.anim % 4.0 > 3.2 {
                    if blink { Key::SitBlink } else { Key::Sit }
                } else if (self.anim * 6.0) as usize % 2 == 0 {
                    Key::Paw
                } else {
                    Key::Sit
                }
            }
            Mode::Crouch | Mode::Watch | Mode::Poop => Key::Crouch,
            Mode::Kick => Key::Paw,
            Mode::Sleep => {
                if self.human {
                    Key::Sleep
                } else if (self.anim * 0.8) as usize % 2 == 0 {
                    Key::Curl
                } else {
                    Key::CurlBreath
                }
            }
            Mode::Happy => Key::Happy,
            Mode::Alert => Key::Alert,
            Mode::Air => {
                if self.flipping {
                    ROLL[(self.anim * 12.0) as usize % 4]
                } else if self.scared {
                    Key::Drag
                } else {
                    Key::Air
                }
            }
            Mode::Drag => Key::Drag,
            Mode::Hidden => Key::Stand,
            Mode::Sulk => Key::LieBlink,
            Mode::Climb => {
                if self.climb_moving && (self.anim * 6.0) as usize % 2 == 1 { Key::Climb1 } else { Key::Climb0 }
            }
            Mode::Act => {
                let k = self.seq_key();
                match k {
                    Key::Stand if blink => Key::Blink,
                    Key::Sit if blink => Key::SitBlink,
                    Key::Lie if blink => Key::LieBlink,
                    _ => k,
                }
            }
        }
    }

    /// Sitting at either end of a window it stands on, where the legs can hang over the edge.
    fn at_ledge_end(&self) -> bool {
        self.ground.is_some_and(|g| g.hwnd != 0 && (self.x - g.left as f32).min(g.right as f32 - self.x) < self.half_w + 6.0)
    }

    fn seq_total(&self) -> f32 {
        self.seq.iter().map(|s| s.1).sum()
    }

    /// Current frame of the scripted animation (Mode::Act).
    fn seq_key(&self) -> Key {
        let total = self.seq_total();
        if total <= 0.0 {
            return Key::Stand;
        }
        let mut t = if self.seq_loop { self.anim % total } else { self.anim.min(total - 0.001) };
        for &(k, d) in self.seq {
            if t < d {
                return k;
            }
            t -= d;
        }
        self.seq.last().map(|s| s.0).unwrap_or(Key::Stand)
    }

    /// The scripted animation started inside an activity is over (activities are not
    /// advanced by the idle mode logic, so they check this themselves).
    fn act_over(&self) -> bool {
        self.mode != Mode::Act || self.seq_done() || (self.seq_loop && self.timer <= 0.0)
    }

    /// A one-shot scripted animation has played to its end.
    fn seq_done(&self) -> bool {
        self.mode == Mode::Act && !self.seq_loop && self.anim >= self.seq_total()
    }

    /// Plays a scripted animation; `looped` repeats it until `t` seconds pass.
    fn play(&mut self, seq: &'static [(Key, f32)], looped: bool, t: f32) {
        self.after_act = AfterAct::Idle;
        self.seq = seq;
        self.seq_loop = looped;
        self.set_mode(Mode::Act, t);
    }

    /// High-level state, for logs and for the app (night mode, sounds).
    /// Dizzy from shaking or about to throw up.
    pub fn unwell(&self) -> bool {
        self.dizzy_t > 0.0 || self.sick > 0
    }

    pub fn state(&self) -> State {
        if self.mode == Mode::Act {
            match self.feel_anim {
                FeelAnim::Cry => return State::Crying,
                FeelAnim::Sad => return State::Sad,
                _ => {}
            }
        }
        if self.think_t > 0.0 {
            return State::Thinking;
        }
        if self.talk_t > 0.0 && self.activity == Activity::None {
            return State::Talking;
        }
        match self.activity {
            Activity::Beauty => return State::Beauty,
            Activity::Social => return if self.social == Social::Fight { State::Playing } else { State::Interacting },
            Activity::Feed => return State::Eating,
            Activity::Work => return State::Working,
            Activity::Ball | Activity::Toy | Activity::Play => return State::Playing,
            Activity::Mischief => return State::Mischief,
            Activity::Bath => return if self.human { State::Bathing } else { State::Cleaning },
            Activity::Wc => return State::Toilet,
            Activity::Game | Activity::Gaming => return State::Gaming,
            Activity::Exercise => return State::Exercising,
            Activity::Sleep => return if self.waking { State::WakingUp } else { State::Sleeping },
            Activity::Dance => return State::Dancing,
            Activity::None => {}
        }
        if self.waking {
            return State::WakingUp;
        }
        if self.interact_t > 0.0 {
            return State::Interacting;
        }
        match self.mode {
            Mode::Walk if self.pace > 1.6 => State::Running,
            Mode::Walk | Mode::Climb | Mode::Carry => State::Walking,
            Mode::Chase | Mode::Hunt | Mode::Grab => State::Running,
            Mode::Sleep => State::Sleeping,
            Mode::Eat => State::Eating,
            Mode::Poop | Mode::Pee => State::Toilet,
            Mode::Drag | Mode::Happy | Mode::Swat | Mode::Beg => State::Interacting,
            Mode::Kick | Mode::Crouch | Mode::Watch => State::Playing,
            _ => State::Idle,
        }
    }

    /// How hard the pet works this tick (drains or restores energy).
    fn effort(&self) -> Effort {
        if self.mode == Mode::Sleep {
            return Effort::Sleep;
        }
        if matches!(self.activity, Activity::Exercise | Activity::Ball) {
            return Effort::Heavy;
        }
        if self.activity == Activity::Dance {
            return self.dance_effort();
        }
        match self.mode {
            Mode::Chase | Mode::Hunt | Mode::Grab | Mode::Climb | Mode::Kick | Mode::Crouch => Effort::Heavy,
            Mode::Walk if self.pace > 1.6 => Effort::Heavy,
            Mode::Walk | Mode::Carry | Mode::Beg | Mode::Swat => Effort::Light,
            Mode::Corner if self.swat_moving => Effort::Light,
            _ => Effort::Rest,
        }
    }

    /// Sounds tied to poses and toys: the camera on a selfie, the rope swishing under each
    /// hop, a squeak when the toy mouse is played with.
    pub fn cue_sounds(&mut self, props: &Props) {
        let k = self.key();
        if k != self.cue_key {
            self.cue_key = k;
            if k == Key::Selfie && self.human {
                self.sfx(Sfx::Shutter);
            }
            if k == Key::Air && self.activity == Activity::Exercise && self.ex == Exercise::Rope {
                self.sfx(Sfx::Swish);
            }
        }
        if props.ball.as_ref().is_some_and(|b| b.kind == BallKind::Mouse) {
            for s in &mut self.sounds {
                if *s == Sfx::Play {
                    *s = Sfx::Squeak;
                }
            }
        }
    }

    fn sfx(&mut self, s: Sfx) {
        if self.sounds.len() < 4 {
            self.sounds.push(s);
        }
    }

    /// People sometimes mutter to themselves while idle (hi, hello, blah blah...).
    fn chatter(&mut self, rng: &mut Rng) {
        if self.human && rng.chance(0.15) {
            self.say(Topic::Chatter);
            let r = rng.range(0.0, 1.0);
            if r < 0.7 {
                self.sfx(Sfx::Talk);
            } else {
                self.hum(if r < 0.85 { Sfx::Sing } else { Sfx::Hum });
            }
        }
    }

    /// The pet's own voice: a meow for animals, a hum for people.
    fn voice(&mut self) {
        if self.human {
            self.hum(Sfx::Hum);
        } else {
            self.sfx(Sfx::Meow);
        }
    }

    /// Humming, whistling or singing to itself: at most once every `HUM_GAP` seconds.
    fn hum(&mut self, s: Sfx) {
        if self.hum_cd <= 0.0 {
            self.hum_cd = HUM_GAP;
            self.sfx(s);
        }
    }

    /// Screen px the pet is drawn below its feet (sitting behind furniture); negative = raised.
    pub fn sink_px(&self, s: f32) -> f32 {
        self.sink * s
    }

    /// What the pet is dreaming of while its dream bubble shows.
    pub fn dream(&self) -> Option<usize> {
        (self.dream_t > 0.0 && self.mode == Mode::Sleep).then_some(self.dream_kind)
    }

    /// Equipment drawn with the pet: jump rope, barbell, gamepad, dream bubble.
    pub fn gear(&self, s: f32) -> Option<View> {
        let h = (self.body_h / s).round() as i32;
        let hw = (self.half_w / s).round() as i32;
        let main = self.phase == PH_MAIN;
        let g = if self.dream_t > 0.0 && self.mode == Mode::Sleep {
            Gear::Dream(self.dream_kind, (self.anim * 3.0) as usize, self.facing as i32)
        } else if self.activity == Activity::Exercise && main && self.ex == Exercise::Rope {
            // One turn per hop, passing under the feet in the middle of the jump.
            Gear::Rope(((self.anim % 0.34) / 0.34 * 6.0 + 2.0) as usize % 6)
        } else if self.activity == Activity::Exercise && main && self.ex == Exercise::Weights && self.mode == Mode::Act {
            Gear::Barbell(if self.seq_key() == Key::ArmsUp { h * 92 / 100 } else { h * 50 / 100 })
        } else if self.activity == Activity::Gaming && main && self.mode == Mode::Act {
            // In both hands in the lap while playing, put down on the floor beside it otherwise.
            if matches!(self.seq_key(), Key::Pad0 | Key::Pad1) {
                Gear::Gamepad(0, h * 22 / 100)
            } else {
                Gear::Gamepad(self.facing as i32 * (hw + 5), 0)
            }
        } else if self.bags_t > 0.0 && self.human && !self.uses_scene() && !matches!(self.mode, Mode::Sleep | Mode::Air | Mode::Drag | Mode::Climb) {
            Gear::Bags(self.facing as i32)
        } else {
            return None;
        };
        let (c, layer) = g.comp(h, hw);
        c.view(self.x, self.y + self.sink * s, s, layer)
    }

    /// A person not yet tired of standing stays on their feet where the code would sit them down.
    fn seat_or_stand(&self, m: Mode) -> Mode {
        if m == Mode::Sit && !self.wants_seat() { Mode::Idle } else { m }
    }

    fn set_mode(&mut self, m: Mode, t: f32) {
        let m = self.seat_or_stand(m);
        self.feel_anim = FeelAnim::None;
        if !matches!(m, Mode::Corner | Mode::Air | Mode::Walk | Mode::Chase) {
            self.corner_hunt = false;
        }
        // Already sitting: no sitting-down step again.
        let seated = m == Mode::Sit && matches!(self.mode, Mode::Sit | Mode::Beg | Mode::Corner | Mode::Work | Mode::Groom);
        self.mode = m;
        self.timer = t;
        self.anim = if seated { SIT_DOWN_SECS } else { 0.0 };
        if m == Mode::Sit && !seated {
            self.sit_style = Key::Sit;
        }
        self.emit = 0.0;
        if m != Mode::Walk {
            self.pace = 1.0;
        }
        if !matches!(m, Mode::Walk | Mode::Idle) {
            self.crawl = false;
        }
        self.flipping = false;
        self.dazed = false;
    }

    /// Switches mode only if different, so the animation is not restarted.
    fn ensure(&mut self, m: Mode) {
        let m = self.seat_or_stand(m);
        if self.mode != m {
            self.set_mode(m, 0.0);
        }
    }

    /// Thrown rather than put down.
    pub fn flung(&self) -> bool {
        self.mode == Mode::Air && self.vx.hypot(self.vy) > 400.0
    }

    fn fall(&mut self, vx: f32, vy: f32) {
        self.ground = None;
        self.wall = None;
        self.climb_goal = None;
        self.vx = vx;
        self.vy = vy;
        self.scared = false;
        self.set_mode(Mode::Air, 0.0);
    }

    fn spawn(&mut self, glyph: Glyph, x: f32, y: f32, vx: f32, vy: f32, life: f32) {
        if self.particles.len() < 14 {
            self.particles.push(Particle { glyph, x, y, vx, vy, life, held: false });
        }
    }

    /// Puts a small thing (cup, comb, lipstick) in the pet's hand at (x, y) by the head.
    fn hold(&mut self, glyph: Glyph, x: f32, y: f32, life: f32) {
        self.particles.retain(|p| p.glyph != glyph);
        if self.particles.len() < 14 {
            self.particles.push(Particle { glyph, x, y, vx: 0.0, vy: 0.0, life, held: true });
        }
    }

    /// Particles to draw with the current pose: things held in the hand show only while the hand holds them.
    pub fn parts(&self) -> Vec<(Glyph, i32, i32)> {
        let key = self.key();
        self.particles
            .iter()
            .filter(|p| !p.held || holds(key, p.glyph))
            .map(|p| (p.glyph, p.x.round() as i32, p.y.round() as i32))
            .collect()
    }

    /// A single heart at most, and none while one is still floating, so love stays subtle.
    fn hearts(&mut self, _n: usize, rng: &mut Rng) {
        if self.particles.iter().any(|p| p.glyph == Glyph::Heart) {
            return;
        }
        let x = rng.range(-8.0, 4.0);
        let vx = rng.range(-4.0, 4.0);
        self.spawn(Glyph::Heart, x, -4.0, vx, -14.0, 1.2);
    }

    fn sparkles(&mut self, rng: &mut Rng) {
        for _ in 0..4 {
            let (x, y) = (rng.range(-14.0, 10.0), rng.range(-2.0, 10.0));
            self.spawn(Glyph::Sparkle, x, y, 0.0, -6.0, 0.9);
        }
    }

    /// Feeds the pet. Humans pay coins and eat at a table; returns false if there are not enough.
    /// Animals get a bowl dropped from the cursor.
    pub fn feed(&mut self, props: &mut Props, mis: &mut Mischief, cursor: (f32, f32), world: &World) -> bool {
        self.touched();
        if self.human {
            if self.needs.coins < FOOD_PRICE {
                self.particles.retain(|p| p.glyph != Glyph::Bang);
                self.spawn(Glyph::Bang, -1.0, -10.0, 0.0, 0.0, 0.8);
                return false;
            }
            self.needs.coins -= FOOD_PRICE;
            self.begin_activity(Activity::Feed, props, mis);
            return true;
        }
        self.begin_activity(Activity::Feed, props, mis);
        let v = world.virt;
        let half = props.bowl_half();
        // The bowl lands on whatever is under the cursor, fully on it (not hanging over the edge).
        let (x, ground) = match world.find_landing(cursor.0, cursor.1, v.bottom as f32 + 1.0) {
            Some(s) => (cursor.0.clamp(s.left as f32 + half, (s.right as f32 - half).max(s.left as f32 + half)), s.y as f32),
            None => match self.ground {
                Some(g) => (self.spot_ahead(g, half, 4.0), g.y as f32),
                None => (cursor.0, self.y),
            },
        };
        props.bowl = Some(Bowl::drop_from(x, cursor.1, ground));
        self.brain.feel(Feel::Novelty);
        true
    }

    pub fn bathe(&mut self, props: &mut Props, mis: &mut Mischief) {
        self.touched();
        self.begin_activity(Activity::Bath, props, mis);
    }

    /// The user clicked the bedside lamp: wakes the pet, or toggles the lamp while awake. True
    /// when it woke the pet.
    pub fn lamp_clicked(&mut self, props: &mut Props) -> bool {
        self.touched();
        if self.can_rouse() {
            self.wake_req = true;
            self.groggy = 0.0;
            return true;
        }
        if let Some(sc) = &mut props.scene {
            sc.lamp = !sc.lamp;
        }
        false
    }

    /// Asleep in bed and to be woken by a touch. One sent to bed sleeps on until it is rested,
    /// except at night, when its sleep has no other end than the morning.
    fn can_rouse(&self) -> bool {
        self.activity == Activity::Sleep && self.phase >= PH_MAIN && !self.waking && (!self.ordered || self.bedtime)
    }

    /// The user turned the light on at night: whether asleep or half asleep, it is up now.
    pub fn light_on(&mut self, props: &mut Props, mis: &mut Mischief) {
        self.touched();
        self.groggy = 0.0;
        if self.activity == Activity::Sleep {
            self.stop_sleep(props, mis);
        } else if self.mode == Mode::Sleep {
            self.wake_up();
        }
    }

    /// Touched at night: stays up for a little while, yawning and rubbing its eyes.
    fn drowse(&mut self) {
        self.groggy = GROGGY;
        self.say(Topic::Sleepy);
        self.particles.retain(|p| p.glyph != Glyph::Zed);
        self.sfx(Sfx::Yawn);
        self.play(if self.human { DROWSY_HUMAN } else { DROWSY_ANIMAL }, false, 0.0);
    }

    /// Menu "sleep" while already in bed: wake up (or cancel if not asleep yet).
    pub fn stop_sleep(&mut self, props: &mut Props, mis: &mut Mischief) {
        if self.phase >= PH_MAIN && !self.waking {
            self.wake_req = true;
        } else if !self.waking {
            self.end_activity(props, mis);
        }
    }

    /// The user collected the pet's gift.
    pub fn gift_taken(&mut self, rng: &mut Rng) {
        self.touched();
        self.brain.feel(Feel::Played);
        self.needs.bump(4.0);
        self.needs.coins += 3;
        self.hearts(3, rng);
        self.sfx(Sfx::Happy);
        self.sfx(Sfx::Coin);
    }

    /// Wants the screen dimmed: the pet sleeps in bed with the lamp off.
    pub fn night(&self, props: &Props) -> bool {
        self.activity == Activity::Sleep
            && self.mode == Mode::Sleep
            && props.scene.as_ref().is_some_and(|s| s.kind == SceneKind::Bed && !s.lamp)
    }

    /// The user dropped a poop into the trash bin.
    pub fn poop_binned(&mut self, rng: &mut Rng) {
        self.touched();
        self.needs.bump(5.0);
        self.hearts(1, rng);
    }

    /// The user just asked the pet to do something.
    pub fn noticed(&mut self) {
        self.touched();
    }

    /// Starts an activity the user asked for (counts as attention from the user).
    pub fn start_activity(&mut self, a: Activity, props: &mut Props, mis: &mut Mischief) {
        if a != Activity::Ball {
            self.touched();
        }
        self.begin_activity(a, props, mis);
    }

    /// What the pet does now was the user's order: it holds on to it (see `ordered`).
    pub fn obey(&mut self) {
        self.order_mode = self.mode;
        self.ordered = self.activity != Activity::None || matches!(self.mode, Mode::Sit | Mode::Lie | Mode::Corner) || (self.mode == Mode::Act && self.seq_loop);
    }

    /// An order is over once its job is done: a pose when the pet gets hungry, or when
    /// something else moved it.
    fn keep_order(&mut self) {
        if !self.ordered || self.activity != Activity::None {
            return;
        }
        if self.mode != self.order_mode || self.needs.hungry() {
            self.ordered = false;
        } else {
            self.timer = self.timer.max(1.0);
        }
    }

    /// An ordered pastime (game, exercise, make-up) goes on until the pet is hungry or worn out.
    pub(super) fn keep_at_it(&mut self) {
        if self.ordered && !self.needs.hungry() && !self.brain.tired() {
            self.left = self.left.max(5.0);
        }
    }

    /// Energy at which it wakes by itself: a full bar when it was sent to bed.
    pub(super) fn rested_at(&self) -> f32 {
        if self.ordered { 99.5 } else { 98.0 }
    }

    /// Starts an activity the pet chose by itself.
    fn begin_activity(&mut self, a: Activity, props: &mut Props, mis: &mut Mischief) {
        self.end_activity(props, mis);
        self.ordered = false;
        self.activity = a;
        self.act_t = 0.0;
        self.act_cd = 0.0;
        self.phase = PH_GO;
        self.phase_t = 0.0;
        self.sub = 0;
        self.coin_t = COIN_EVERY;
        self.stop_work = false;
        self.waking = false;
        self.wake_req = false;
        self.scrubbing = false;
        self.bath_progress = 0.0;
        if self.ground.is_some() && !matches!(self.mode, Mode::Air | Mode::Drag) {
            self.set_mode(Mode::Sit, 0.0);
        }
    }

    /// Starts an exercise session (human).
    pub fn start_exercise(&mut self, ex: Exercise, props: &mut Props, mis: &mut Mischief) {
        self.begin_activity(Activity::Exercise, props, mis);
        self.ex = ex;
    }

    /// Starts autonomous play with a ball, yarn or toy mouse.
    pub fn start_ball(&mut self, kind: BallKind, props: &mut Props, mis: &mut Mischief) {
        self.begin_activity(Activity::Ball, props, mis);
        self.ball_kind = self.toy_for(kind);
    }

    /// Starts playing with the ball that is already out (nothing new appears).
    pub fn play_with_ball(&mut self, props: &mut Props, mis: &mut Mischief) {
        let Some(kind) = props.ball.as_ref().map(|b| b.kind) else { return };
        self.begin_activity(Activity::Ball, props, mis);
        self.ball_kind = kind;
    }

    /// Each animal has its own toys: the cat keeps ball, yarn and mouse; the others get theirs.
    fn toy_for(&self, kind: BallKind) -> BallKind {
        if self.human {
            return kind;
        }
        match (self.species, kind) {
            (Species::Cat, k) => k,
            (Species::Dog, BallKind::Ball) => BallKind::Ball,
            (Species::Dog, _) => BallKind::Bone,
            (Species::Rabbit, _) => BallKind::Carrot,
            (Species::Lizard, _) => BallKind::Cricket,
            (Species::Roach, _) => BallKind::Crumb,
            (Species::Snake, _) => BallKind::Mouse,
            (Species::Parrot, _) => BallKind::Ball,
            (Species::Duck, BallKind::Ball) => BallKind::Ball,
            (Species::Duck, _) => BallKind::Crumb,
        }
    }

    /// Throws a ball from the cursor for the pet to chase.
    pub fn throw_ball(&mut self, cursor: (f32, f32), props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.start_ball(BallKind::Ball, props, mis);
        let dir = if cursor.0 < self.x { 1.0 } else { -1.0 };
        props.ball = Some(Ball::new(cursor.0, cursor.1, dir * rng.range(250.0, 600.0), -rng.range(200.0, 500.0), self.ball_kind));
        self.brain.feel(Feel::Played);
    }

    /// Starts playing with the UI element the app just found.
    pub fn start_mischief(&mut self, id: u32, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.begin_activity(Activity::Mischief, props, mis);
        self.target = Some(id);
        let r = rng.f32();
        self.mis_kind = match r {
            r if r < 0.2 => MisKind::Toss,
            r if r < 0.28 => MisKind::Push,
            r if r < 0.36 => MisKind::Tilt,
            r if r < 0.46 => MisKind::Scratch,
            r if r < 0.52 => MisKind::Cover,
            r if r < 0.61 => MisKind::Spin,
            r if r < 0.7 => MisKind::Bat,
            r if r < 0.76 => MisKind::Wiggle,
            r if r < 0.9 => MisKind::Bite,
            _ => MisKind::Scramble,
        };
        // Buttons and boxes have no words to jumble.
        if self.mis_kind == MisKind::Scramble && mis.boxy(id) {
            self.mis_kind = MisKind::Bite;
        }
    }

    /// Goes to chew a corner off the window corner the app found.
    pub fn start_bite(&mut self, id: u32, props: &mut Props, mis: &mut Mischief) {
        self.begin_activity(Activity::Mischief, props, mis);
        self.target = Some(id);
        self.mis_kind = MisKind::Bite;
    }

    pub fn end_activity(&mut self, props: &mut Props, mis: &mut Mischief) {
        match self.activity {
            Activity::None => {}
            Activity::Feed => {
                if let Some(b) = &mut props.bowl {
                    b.fade.get_or_insert(0.6);
                }
            }
            // Toys stay out until the user puts them away (in the bin); the yarn on its string drops.
            Activity::Ball => {}
            Activity::Toy => props.drop_toy(),
            Activity::Mischief => {
                if let Some(id) = self.target.take() {
                    mis.release(id, 0.0, 0.0);
                }
            }
            Activity::Bath | Activity::Game | Activity::Work | Activity::Sleep | Activity::Exercise | Activity::Gaming | Activity::Beauty | Activity::Social => {}
            Activity::Dance => self.dance_key = None,
            Activity::Play => {
                if let Some(g) = &mut props.gift {
                    if g.held {
                        props.gift = None;
                    }
                }
            }
            Activity::Wc => {
                if let Some(w) = &mut props.wc {
                    w.busy = false;
                    w.fade.get_or_insert(0.5);
                }
            }
        }
        props.scene = None;
        if let Some(c) = &mut props.cursor {
            if c.state == CursorState::Held {
                c.throw(self.facing * 200.0, -150.0);
            }
        }
        self.activity = Activity::None;
        self.ordered = false;
        self.sink_to = 0.0;
        self.waking = false;
        self.scrubbing = false;
        if matches!(
            self.mode,
            Mode::Eat | Mode::Work | Mode::Watch | Mode::Crouch | Mode::Carry | Mode::Hidden | Mode::Act
        ) || (self.mode == Mode::Sleep && self.sink != 0.0)
        {
            self.set_mode(Mode::Idle, 1.0);
        }
    }

    /// Finishes the current activity normally, keeping the pose the activity code just set.
    fn finish_activity(&mut self, props: &mut Props) {
        props.scene = None;
        self.activity = Activity::None;
        self.ordered = false;
        self.sink_to = 0.0;
        self.waking = false;
        self.scrubbing = false;
    }

    pub fn press(&mut self, c: (f32, f32)) {
        self.touched();
        self.press = Some(Press { start: c, off: (c.0 - self.x, c.1 - self.y) });
    }

    /// Returns true if the position changed.
    /// Follows the cursor while carried, kept inside `area` (work area under the cursor).
    pub fn drag_move(&mut self, c: (f32, f32), now: f64, area: RECT) -> bool {
        let Some((start, off)) = self.press.as_ref().map(|p| (p.start, p.off)) else { return false };
        if self.mode != Mode::Drag {
            let (dx, dy) = (c.0 - start.0, c.1 - start.1);
            if dx * dx + dy * dy < 25.0 {
                return false;
            }
            self.ground = None;
            self.wall = None;
            self.climb_goal = None;
            // Picked up mid-walk: the old route is dropped, it sets off afresh from where it lands.
            self.path = None;
            self.roam_yaw = None;
            self.particles.retain(|p| p.glyph != Glyph::Zed);
            self.samples.clear();
            self.sink = 0.0;
            self.sink_to = 0.0;
            self.dream_t = 0.0;
            // Lifted out of the wash basin: the bath waits until it is put back in.
            if self.activity == Activity::Bath && !self.human && self.phase == PH_MAIN {
                self.phase = PH_WAIT;
                self.scrubbing = false;
                self.act_t = 0.0;
            }
            self.ordered = false;
            if self.bedtime {
                self.groggy = GROGGY;
            }
            self.set_mode(Mode::Drag, 0.0);
            self.sfx(Sfx::Startle);
        }
        let (l, r) = (area.left as f32 + self.half_w, (area.right as f32 - self.half_w).max(area.left as f32 + self.half_w));
        let (t, b) = (area.top as f32 + self.body_h, (area.bottom as f32).max(area.top as f32 + self.body_h));
        self.x = (c.0 - off.0).clamp(l, r);
        self.y = (c.1 - off.1).clamp(t, b);
        if let Some(&(_, px, py)) = self.samples.last() {
            self.count_shake(c.0 - px, c.1 - py);
        }
        self.samples.push((now, c.0, c.1));
        if self.samples.len() > 8 {
            self.samples.remove(0);
        }
        true
    }

    /// Counts a shake each time the carried pet is swung back the other way.
    fn count_shake(&mut self, dx: f32, dy: f32) {
        for (i, d) in [dx, dy].into_iter().enumerate() {
            if d.abs() < 1.0 {
                continue;
            }
            if d.signum() != self.shake_sign[i] {
                if self.shake_run[i] > 40.0 {
                    self.shake += 1.0;
                    if self.shake >= SHAKE_DIZZY && self.shake < SHAKE_DIZZY + 1.0 {
                        self.sfx(Sfx::Dizzy);
                    } else if self.shake >= SHAKE_SICK && self.sick != 3 {
                        // Still being shaken: it throws up right there in the air.
                        self.sick = 3;
                        self.throw_up();
                    }
                }
                self.shake_sign[i] = d.signum();
                self.shake_run[i] = 0.0;
            }
            self.shake_run[i] += d.abs();
        }
    }

    /// Being sick: the sound, a splash from the mouth, and an emptied stomach.
    fn throw_up(&mut self) {
        self.sfx(Sfx::Vomit);
        for k in 0..3 {
            self.spawn(Glyph::Puke, self.facing * (4.0 + k as f32), 3.0, self.facing * (5.0 + k as f32 * 3.0), 10.0 + k as f32 * 5.0, 0.8);
        }
        self.needs.hunger = (self.needs.hunger + 25.0).min(100.0);
        self.needs.mood = (self.needs.mood - 10.0).max(0.0);
        self.brain.like(-6.0);
    }

    /// Affection colours the mood: a well-loved pet cheers up and now and then shows it near
    /// the cursor, a neglected or mistreated one slowly sinks into gloom and keeps away.
    fn fond_step(&mut self, dt: f32, cursor: (f32, f32), rng: &mut Rng) {
        let a = self.brain.affection;
        let m = &mut self.needs.mood;
        if a >= FOND {
            *m = (*m + 0.05 * dt).clamp(40.0, 100.0);
        } else if a < COLD {
            *m = (*m - 0.12 * dt).clamp(0.0, 65.0);
        }
        self.fond_cd -= dt;
        self.hum_cd -= dt;
        if self.fond_cd > 0.0 || !matches!(self.mode, Mode::Idle | Mode::Sit | Mode::Loaf) || self.activity != Activity::None {
            return;
        }
        let near = (cursor.0 - self.x).abs() < self.body_h * 1.5 && (cursor.1 - self.y).abs() < self.body_h * 2.0;
        if a >= FOND && near {
            self.fond_cd = rng.range(15.0, 30.0);
            self.facing = if cursor.0 > self.x { 1.0 } else { -1.0 };
            self.hearts(2, rng);
            self.voice();
            if self.human && rng.chance(0.4) {
                self.say(Topic::Fond);
            }
            self.set_mode(Mode::Happy, 1.5);
        } else if a < COLD && near && !self.manual {
            self.fond_cd = rng.range(8.0, 16.0);
            self.facing = if cursor.0 > self.x { -1.0 } else { 1.0 };
            self.spawn(Glyph::Tear, 3.0, -2.0, 0.0, 6.0, 1.0);
            self.set_mode(Mode::Walk, rng.range(1.2, 2.2));
            self.pace = 1.3;
        } else {
            self.fond_cd = 2.0;
        }
    }

    /// Shakes wear off; a shaken pet reels with stars round its head, or is sick once it is
    /// back on its feet.
    fn shake_step(&mut self, dt: f32) {
        self.shake = (self.shake - dt * 0.7).max(0.0);
        if self.mode == Mode::Drag && self.shake >= SHAKE_DIZZY {
            self.dizzy_t = self.dizzy_t.max(0.3);
        }
        if matches!(self.sick, 1 | 2) && self.press.is_none() && !matches!(self.mode, Mode::Air | Mode::Drag | Mode::Climb) {
            let sick = self.sick == 2;
            self.sick = 0;
            self.dizzy_t = if sick { 4.5 } else { 3.0 };
            if sick {
                self.throw_up();
            } else {
                self.sfx(Sfx::Dizzy);
                self.brain.like(-3.0);
            }
            if self.human {
                self.say(if sick { Topic::Sick } else { Topic::Dizzy });
            }
            self.play(if sick { VOMIT } else { DIZZY }, false, 0.0);
        }
        if self.mode == Mode::Act && self.seq == VOMIT && self.seq_key() == Key::Crouch && !self.particles.iter().any(|p| p.glyph == Glyph::Puke) {
            self.spawn(Glyph::Puke, self.facing * 4.0, 3.0, self.facing * 6.0, 14.0, 0.6);
        }
        if self.dizzy_t > 0.0 {
            self.dizzy_t -= dt;
            self.particles.retain(|p| p.glyph != Glyph::Star);
            if self.dizzy_t > 0.0 {
                let a = self.dizzy_t * 7.0;
                for k in 0..3 {
                    let t = a + k as f32 * 2.094;
                    self.spawn(Glyph::Star, t.cos() * 8.0 - 2.0, -3.0 + t.sin() * 2.0, 0.0, 0.0, 0.08);
                }
            }
        }
    }

    pub fn release(&mut self, c: (f32, f32), now: f64, world: &World, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        let Some(_) = self.press.take() else { return };
        self.touched();
        if self.sick == 3 {
            self.sick = 1;
        } else if self.mode == Mode::Drag && self.shake >= SHAKE_DIZZY {
            self.sick = if self.shake >= SHAKE_SICK { 2 } else { 1 };
        }
        self.shake = 0.0;
        if self.mode == Mode::Drag {
            // Throw velocity = average cursor motion over the last ~100 ms.
            let (mut vx, mut vy) = (0.0, 0.0);
            if let Some(&(t0, x0, y0)) = self.samples.iter().find(|s| now - s.0 < 0.1) {
                let dt = (now - t0) as f32;
                if dt > 0.005 {
                    vx = (c.0 - x0) / dt;
                    vy = (c.1 - y0) / dt;
                }
            }
            let gentle = (vx * vx + vy * vy).sqrt() < 400.0;
            // Dropped into the wash basin: the bath can start.
            if gentle && self.activity == Activity::Bath && !self.human && self.drop_in_basin(props) {
                return;
            }
            // Picked up in the middle of something that needs a spot (desk, bed, tub...): give it up.
            if self.uses_scene() && !(self.activity == Activity::Bath && !self.human) {
                self.end_activity(props, mis);
            }
            // A gentle drop leaves the pet right where it was put.
            if gentle && self.place(world) {
                return;
            }
            let lim = 2600.0;
            self.fall(vx.clamp(-lim, lim), vy.clamp(-lim, lim));
            self.scared = vx.abs() + vy.abs() > 600.0;
            if self.scared {
                self.brain.like(-1.0);
            }
            if vx.abs() > 50.0 {
                self.facing = vx.signum();
            }
        } else {
            self.click(c, props, rng);
        }
    }

    /// The current activity takes place at a scene spot.
    fn uses_scene(&self) -> bool {
        match self.activity {
            // An animal with its own home sleeps there, with no scene window.
            Activity::Sleep => self.human || self.companion || self.home.is_none(),
            Activity::Work | Activity::Exercise | Activity::Gaming | Activity::Bath | Activity::Beauty => true,
            Activity::Feed => self.human,
            _ => false,
        }
    }

    /// Settles the pet where the user dropped it: on a nearby edge, clinging to a nearby wall,
    /// or perched on the window (or desktop) under it.
    fn place(&mut self, world: &World) -> bool {
        if self.roam {
            // Free-roam: it stays right where it was put (no edges or walls to cling to).
            self.roam_ground();
            self.set_mode(Mode::Sit, 2.0);
            return true;
        }
        let (x, y) = (self.x, self.y);
        if let Some(s) = world
            .surfaces
            .iter()
            .filter(|s| x >= s.left as f32 && x <= s.right as f32 && (s.y as f32 - y).abs() < 30.0)
            .min_by_key(|s| (s.y as f32 - y).abs() as i32)
            .copied()
        {
            if self.land_on(s) {
                self.set_mode(Mode::Sit, 3.0);
                return true;
            }
        }
        let half = self.climb_w / 2.0;
        if let Some(w) = world
            .walls
            .iter()
            .find(|w| {
                let cx = w.x as f32 + w.side as f32 * half;
                (cx - x).abs() < half + 12.0 && y - self.climb_h > w.top as f32 && y < w.bottom as f32
            })
            .copied()
        {
            self.start_climb(w, -1.0, y);
            self.climb_pause = 4.0;
            return true;
        }
        let (hwnd, wl, wt) = match world.window_under(x as i32, (y - self.body_h * 0.5) as i32) {
            Some((h, r)) => (h, r.left, r.top),
            None => (0, 0, 0),
        };
        let reach = self.half_w + 70.0;
        self.ground = Some(Ground {
            hwnd,
            left: (x - reach) as i32,
            right: (x + reach) as i32,
            y: y as i32,
            win_left: wl,
            win_top: wt,
            perch: true,
        });
        self.perch_t = 300.0;
        self.set_mode(Mode::Sit, 3.0);
        true
    }

    fn start_climb(&mut self, w: Wall, dir: f32, feet_y: f32) {
        if self.roam {
            // No walls to climb in free-roam: carry on from here.
            self.roam_ground();
            self.set_mode(Mode::Idle, 0.5);
            return;
        }
        self.ground = None;
        self.climb_goal = None;
        self.wall = Some(w);
        self.climb_dir = dir;
        self.climb_pause = 0.0;
        self.facing = -(w.side as f32);
        self.x = w.x as f32 + w.side as f32 * self.climb_w / 2.0;
        self.y = feet_y;
        self.set_mode(Mode::Climb, 0.0);
    }

    /// Moves along the wall, following its window; tops out onto the window's top edge
    /// or steps off at the bottom.
    fn update_climb(&mut self, dt: f32, world: &World, rng: &mut Rng) {
        let Some(mut w) = self.wall else {
            self.fall_keep(0.0, 0.0);
            return;
        };
        if w.hwnd != 0 {
            let Some(r) = world::window_rect(w.hwnd) else {
                self.want_refresh = true;
                self.fall_keep(0.0, 0.0);
                return;
            };
            let nx = if w.side < 0 { r.left } else { r.right };
            let (dx, dy) = (nx - w.x, r.top - w.top);
            let knock = (self.body_h * 0.6).max(30.0) as i32;
            if dx.abs() > knock || dy.abs() > knock {
                let k = 0.6 / dt.max(0.001);
                self.want_refresh = true;
                self.fall_keep(dx as f32 * k, 0.0);
                self.scared = true;
                return;
            }
            w.x = nx;
            w.top = r.top;
            w.bottom += dy;
            self.x += dx as f32;
            self.y += dy as f32;
            self.wall = Some(w);
        }
        if self.climb_pause > 0.0 {
            self.climb_pause -= dt;
            self.climb_moving = false;
            return;
        }
        // Now and then rest on the wall or jump off it.
        if rng.chance(0.12 * dt) {
            self.climb_pause = rng.range(1.0, 3.0);
            return;
        }
        if rng.chance(0.03 * dt) {
            let side = w.side as f32;
            self.fall_keep(side * 220.0, -250.0);
            return;
        }
        self.climb_moving = true;
        let speed = self.walk_speed() * 0.8;
        self.y += self.climb_dir * speed * dt;
        if self.climb_dir < 0.0 && self.y - self.climb_h <= w.top as f32 {
            // Reached the top: step onto the window's top edge if it is free.
            let tx = w.x as f32 - w.side as f32 * (self.half_w + 4.0);
            let top = world.surface_at(tx, w.top, w.hwnd).filter(|_| w.hwnd != 0);
            match top {
                Some(s) if self.land_on(s) => {
                    self.x = tx;
                    self.facing = -(w.side as f32);
                    self.set_mode(Mode::Idle, 0.6);
                }
                _ => {
                    self.y = w.top as f32 + self.climb_h;
                    self.climb_dir = 1.0;
                    self.climb_pause = rng.range(1.0, 3.0);
                }
            }
            return;
        }
        if self.climb_dir > 0.0 && self.y >= w.bottom as f32 {
            let floor = world
                .surfaces
                .iter()
                .find(|s| (s.y - w.bottom).abs() <= 3 && self.x >= s.left as f32 && self.x <= s.right as f32)
                .copied();
            self.y = w.bottom as f32;
            match floor {
                Some(s) if self.land_on(s) => self.set_mode(Mode::Idle, 0.6),
                _ => self.fall_keep(0.0, 0.0),
            }
        }
    }

    fn click(&mut self, c: (f32, f32), props: &mut Props, rng: &mut Rng) {
        self.tease += 1.0;
        self.interact_t = 1.5;
        let zone = self.zone(c);
        if self.uses_scene() || (self.activity == Activity::Sleep) {
            self.scene_click(props, rng);
            return;
        }
        if self.bedtime && !self.ordered && self.activity == Activity::None && !matches!(self.mode, Mode::Air | Mode::Drag | Mode::Hidden | Mode::Eat) {
            self.drowse();
            return;
        }
        // Holding a pose it was told to: a click only gets a heart.
        if self.ordered {
            self.hearts(1, rng);
            return;
        }
        // Poked again and again: annoyed.
        if self.tease >= 4.0 && !matches!(self.mode, Mode::Air | Mode::Drag | Mode::Hidden) {
            self.tease = 1.5;
            self.brain.feel(Feel::Teased);
            self.needs.bump(-3.0);
            self.facing = if c.0 > self.x { -1.0 } else { 1.0 };
            self.spawn(Glyph::Anger, 2.0, -6.0, 0.0, -3.0, 1.2);
            self.sfx(if self.human { Sfx::Sad } else { Sfx::Hiss });
            self.say(Topic::Annoyed);
            self.play(ANNOYED, false, 0.0);
            return;
        }
        match self.mode {
            Mode::Sleep => {
                self.particles.retain(|p| p.glyph != Glyph::Zed);
                self.wake_up();
            }
            Mode::Air | Mode::Drag | Mode::Hidden | Mode::Eat => {}
            _ => {
                if zone == Zone::Tail && !self.human {
                    self.alert();
                    self.brain.feel(Feel::Teased);
                    self.sfx(Sfx::Hiss);
                    return;
                }
                if self.brain.jumpy() && rng.chance(0.35) {
                    self.alert();
                    self.brain.feel(Feel::Startled);
                    self.sfx(Sfx::Startle);
                    return;
                }
                if !rng.chance(self.brain.responsive()) {
                    // Ignores the user (aloof).
                    self.spawn(Glyph::Dots, -2.0, -8.0, 0.0, -2.0, 1.2);
                    return;
                }
                // Happy hop.
                self.needs.bump(2.0);
                self.brain.feel(Feel::Petted);
                self.sfx(Sfx::Happy);
                let act = self.activity;
                self.fall(0.0, -480.0);
                self.activity = act;
                self.happy_landing = true;
                self.hearts(3, rng);
            }
        }
    }

    /// Gentle wake-up from a nap: rubs eyes, yawns, stretches.
    fn wake_up(&mut self) {
        self.waking = true;
        self.dream_t = 0.0;
        self.sfx(Sfx::Yawn);
        self.play(if self.human { WAKE_HUMAN } else { WAKE_ANIMAL }, false, 0.0);
    }

    /// Where on the body a cursor point is.
    fn zone(&self, c: (f32, f32)) -> Zone {
        let rx = (c.0 - self.x) * self.facing / self.half_w.max(1.0);
        let ry = (self.y - c.1) / self.body_h.max(1.0);
        if self.human {
            if ry > 0.68 {
                Zone::Head
            } else if ry > 0.35 {
                Zone::Belly
            } else {
                Zone::Body
            }
        } else if rx > 0.35 {
            if ry > 0.55 { Zone::Head } else { Zone::Chin }
        } else if rx < -0.55 {
            Zone::Tail
        } else if ry < 0.45 {
            Zone::Belly
        } else {
            Zone::Body
        }
    }

    /// Stroked long enough it falls down laughing, for as long as the hand keeps at it. True
    /// while it laughs.
    fn laugh(&mut self, dt: f32, rubbed: bool, rng: &mut Rng) -> bool {
        if let Some(t) = self.fit {
            if self.mode != Mode::Act {
                // Over, or picked up, clicked or called away in the middle of it.
                self.fit = None;
                if self.mode == Mode::Idle {
                    self.set_mode(Mode::Happy, 1.2);
                }
                return false;
            }
            self.fit = Some(t + dt);
            if rubbed && t < FIT_MAX {
                self.petting = 0.6;
                self.timer = self.timer.max(FIT_TAIL);
            }
            self.laugh_t -= dt;
            if self.laugh_t <= 0.0 {
                self.laugh_t = 0.9;
                self.sfx(if self.human { Sfx::Happy } else { Sfx::Purr });
                self.hearts(1, rng);
            }
            return true;
        }
        self.tickle = if rubbed { self.tickle + dt } else { (self.tickle - dt * 0.7).max(0.0) };
        let free = matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Loaf | Mode::Sit | Mode::Lie | Mode::Groom | Mode::Happy);
        if self.tickle < TICKLE_TIME || !free || self.activity != Activity::None || self.ground.is_none() || self.needs.angry() {
            return false;
        }
        self.tickle = 0.0;
        self.stroke = 0.0;
        self.fit = Some(0.0);
        self.laugh_t = 0.0;
        self.interact_t = 2.0;
        self.brain.feel(Feel::Petted);
        self.needs.bump(3.0);
        self.play(if self.human { GIGGLE_HUMAN } else { GIGGLE_ANIMAL }, true, FIT_TAIL);
        true
    }

    /// Stroking with the cursor (hovering and moving over the pet).
    fn touch(&mut self, dt: f32, inp: &Input, moved: f32, rng: &mut Rng) {
        let on = inp.hover && self.press.is_none();
        if self.laugh(dt, on && moved > 0.5, rng) {
            if on {
                self.touched();
            }
            return;
        }
        if !(inp.hover && self.press.is_none()) {
            self.hover = 0.0;
            self.stroke = (self.stroke - dt * 80.0).max(0.0);
            return;
        }
        self.hover += dt;
        self.touched();
        self.stroke = (self.stroke + moved.min(60.0) - dt * 40.0).max(0.0);
        let calm = matches!(
            self.mode,
            Mode::Idle | Mode::Walk | Mode::Loaf | Mode::Sit | Mode::Lie | Mode::Groom | Mode::Beg | Mode::Happy
        );
        // Stroked long enough in its corner, it gives up sulking (or moping) and cheers up.
        if self.mode == Mode::Corner && !self.swat_moving && self.stroke > 120.0 {
            self.stroke = 0.0;
            self.react_cd = 1.5;
            self.needs.bump(8.0);
            self.brain.feel(Feel::Petted);
            self.hearts(2, rng);
            self.sfx(Sfx::Happy);
            self.set_mode(Mode::Happy, 1.5);
            return;
        }
        if moved > 0.5 && calm && !self.needs.angry() && self.stroke > 15.0 {
            self.petting = 0.6;
        }
        if !calm || self.react_cd > 0.0 || self.needs.angry() {
            if self.mode == Mode::Happy {
                self.timer = self.timer.max(0.6);
            }
            return;
        }
        if self.stroke > 90.0 {
            self.stroke = 0.0;
            self.react_cd = 1.5;
            self.interact_t = 2.0;
            if !rng.chance(self.brain.responsive()) {
                self.facing = -self.facing;
                self.spawn(Glyph::Dots, -2.0, -8.0, 0.0, -2.0, 1.2);
                self.set_mode(Mode::Sit, 2.0);
                return;
            }
            self.brain.feel(Feel::Petted);
            self.needs.bump(1.5);
            match self.zone(inp.cursor) {
                Zone::Belly if !self.human => {
                    if self.brain.affection > 55.0 {
                        self.hearts(3, rng);
                        self.sfx(Sfx::Purr);
                        self.play(BELLY, false, 0.0);
                    } else {
                        self.brain.feel(Feel::Teased);
                        self.spawn(Glyph::Anger, 2.0, -6.0, 0.0, -3.0, 1.2);
                        self.sfx(Sfx::Hiss);
                        self.play(ANNOYED, false, 0.0);
                    }
                }
                Zone::Tail => {
                    self.brain.feel(Feel::Teased);
                    self.alert();
                    self.sfx(Sfx::Hiss);
                }
                Zone::Chin => {
                    self.hearts(2, rng);
                    self.sfx(Sfx::Purr);
                    self.play(CHIN, false, 0.0);
                }
                Zone::Belly => {
                    // People laugh when tickled.
                    self.hearts(2, rng);
                    self.sfx(Sfx::Happy);
                    self.fall_keep(0.0, -300.0);
                    self.happy_landing = true;
                }
                _ => {
                    self.sfx(if self.human { Sfx::Happy } else { Sfx::Purr });
                    if rng.chance(0.25) {
                        self.say(Topic::Petted);
                    }
                    self.set_mode(Mode::Happy, 1.5);
                }
            }
            return;
        }
        if self.hover > 0.4 && self.mode != Mode::Happy && rng.chance(self.brain.responsive().max(0.3)) {
            self.set_mode(Mode::Happy, 1.5);
        }
        if self.mode == Mode::Happy {
            self.timer = self.timer.max(0.6);
        }
    }

    fn alert(&mut self) {
        self.set_mode(Mode::Alert, 0.55);
        self.particles.retain(|p| p.glyph != Glyph::Bang);
        self.spawn(Glyph::Bang, -1.0, -10.0, 0.0, 0.0, 0.55);
    }

    pub fn update(&mut self, dt: f32, inp: &Input, world: &World, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        self.anim += dt;
        self.timer -= dt;
        self.keep_order();
        for cd in [
            &mut self.chase_cd,
            &mut self.act_cd,
            &mut self.mischief_cd,
            &mut self.play_cd,
            &mut self.beg_cd,
            &mut self.corner_cd,
            &mut self.steal_cd,
            &mut self.cursor_cd,
            &mut self.react_cd,
            &mut self.interact_t,
            &mut self.phase_t,
            &mut self.dream_cd,
            &mut self.step_t,
        ] {
            *cd -= dt;
        }
        self.turn_body(dt);
        self.petting -= dt;
        self.sneeze_cd -= dt;
        if self.sneeze_cd <= 0.0 {
            self.sneeze_cd = rng.range(120.0, 360.0);
            if self.human && self.mode == Mode::Idle && self.activity == Activity::None {
                self.sfx(if rng.chance(0.5) { Sfx::Sneeze } else { Sfx::Cough });
                self.spawn(Glyph::Sweat, 2.0, -8.0, 0.0, -2.0, 0.8);
            }
        }
        if self.human {
            let resting = matches!(self.mode, Mode::Sit | Mode::Lie | Mode::Loaf | Mode::Sleep | Mode::Groom | Mode::Work | Mode::Beg | Mode::Corner)
                || self.activity != Activity::None;
            if resting {
                if self.stand_t > 0.0 {
                    self.stand_need = rng.range(45.0, 90.0);
                }
                self.stand_t = 0.0;
            } else {
                self.stand_t += dt;
            }
        }
        self.user_idle += dt;
        self.tease = (self.tease - dt * 0.6).max(0.0);
        self.talk_t -= dt;
        self.think_t -= dt;
        self.cry_cd -= dt;
        self.bedtime = inp.bedtime;
        self.groggy = if self.bedtime { (self.groggy - dt).max(0.0) } else { 0.0 };
        if inp.back {
            self.touched();
        }
        self.lonely_peak = self.lonely_peak.max(self.lonely_stage());
        if self.reunion && !self.reunion_hi {
            self.reunion_hi = true;
            self.brain.emo.loneliness = 0.0;
            self.hearts(3, rng);
            self.sfx(Sfx::Happy);
            self.say(Topic::Reunion);
        }
        if self.activity != Activity::None {
            self.act_t += dt;
        }

        // Stats, emotions, energy
        let petting = self.mode == Mode::Happy && inp.hover;
        let playing = matches!(self.activity, Activity::Ball | Activity::Toy | Activity::Game | Activity::Gaming | Activity::Play)
            || self.mode == Mode::Swat;
        if self.companion {
            // The second pet is looked after by itself: no hunger, dirt or toilet.
            self.needs.hunger = 20.0;
            self.needs.dirt = 0.0;
            self.needs.mood = self.needs.mood.max(70.0);
            self.needs.poop_t = None;
        } else if self.needs.update(dt, props.poops.len(), petting, playing, self.user_idle) {
            self.pending_poop = true;
        }
        let effort = self.effort();
        self.brain.update(dt, &self.needs, effort, self.user_idle, inp.night);

        // Particles
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        // Blinking, tail flicks
        self.blink -= dt;
        if self.blink <= 0.0 {
            self.blink = rng.range(2.5, 5.5);
        }
        self.tail -= dt;
        if self.tail <= 0.0 {
            self.tail_on = !self.tail_on;
            self.tail = rng.range(0.4, 2.2);
        }

        // Sitting down into furniture / getting up again.
        let step = dt * 24.0;
        self.sink += (self.sink_to - self.sink).clamp(-step, step);

        self.bags_t = (self.bags_t - dt).max(0.0);

        self.shake_step(dt);

        // Dream bubbles now and then while asleep.
        if self.mode == Mode::Sleep {
            self.dream_t -= dt;
            if self.dream_cd <= 0.0 {
                self.dream_cd = rng.range(16.0, 30.0);
                self.dream_t = 6.0;
                // People dream of being rich, quarrels, feasts or love; animals of fish, toys, mice, love.
                self.dream_kind = (rng.next_u64() % 4) as usize + if self.human { 4 } else { 0 };
            }
            if self.timer > 0.0 && rng.chance(dt / 9.0) {
                self.sfx(Sfx::Snore);
            }
        } else {
            self.dream_t = 0.0;
            self.dream_cd = self.dream_cd.max(6.0);
        }

        let (cx, cy) = inp.cursor;
        let moved = {
            let (dx, dy) = (cx - self.last_cursor.0, cy - self.last_cursor.1);
            (dx * dx + dy * dy).sqrt()
        };
        let cursor_speed = moved / dt.max(0.001);
        self.last_cursor = inp.cursor;
        self.fond_step(dt, inp.cursor, rng);
        if moved < 2.0 {
            self.still_t += dt;
        } else {
            self.still_t = 0.0;
        }

        // A carried item follows the mouth; it is dropped when the pet is lifted or falls.
        let mouth = self.mouth();
        if let Some(id) = self.held {
            match mis.state(id) {
                Some(GrabState::Held) if self.mode == Mode::Drag => {
                    mis.release(id, 0.0, 0.0);
                    self.held = None;
                }
                Some(GrabState::Held) => mis.hold_at(id, mouth.0, mouth.1 + self.body_h * 0.2),
                _ => self.held = None,
            }
        }
        if let Some(id) = self.target {
            if mis.state(id) == Some(GrabState::Held) {
                if matches!(self.mode, Mode::Drag | Mode::Air) {
                    mis.release(id, self.vx * 0.5, self.vy.min(0.0) * 0.5);
                    self.target = None;
                    self.activity = Activity::None;
                } else if self.mis_kind != MisKind::Push {
                    mis.hold_at(id, mouth.0, mouth.1);
                }
            }
        }
        if let Some(b) = &mut props.bowl {
            if b.held {
                if self.mode == Mode::Beg {
                    b.x = mouth.0;
                    b.y = mouth.1 + props.s * 2.0;
                } else {
                    props.bowl = None;
                }
            }
        }
        if let Some(g) = &mut props.gift {
            if g.held {
                g.x = mouth.0;
                g.y = mouth.1 + props.s * 4.0;
            }
        }
        // The cursor copy hangs from the mouth; it is thrown away when the pet stops carrying it.
        let carrying_cursor = matches!(self.mode, Mode::Grab) || (self.activity == Activity::Play && self.play_kind == PlayKind::CarryCursor);
        if let Some(c) = &mut props.cursor {
            if c.state == CursorState::Held {
                if carrying_cursor && !matches!(self.mode, Mode::Drag | Mode::Air) {
                    c.x = mouth.0 + self.facing * props.cursor_ps * 2.0;
                    c.y = mouth.1 - props.cursor_ps * 4.0;
                } else {
                    c.throw(self.facing * rng.range(300.0, 600.0), -rng.range(250.0, 450.0));
                    self.sfx(Sfx::Drop);
                }
            }
        }
        // Cursor games last at most CURSOR_PLAY seconds, then the pet calms down for a while.
        // Running after a ball or toy is not a cursor game; carrying the pointer off has its own limit.
        let after_cursor = matches!(self.mode, Mode::Chase | Mode::Hunt | Mode::Grab) && self.activity == Activity::None;
        if after_cursor {
            self.cursor_play += dt;
            if self.cursor_play > CURSOR_PLAY {
                self.cursor_play = 0.0;
                self.cursor_cd = rng.range(40.0, 90.0);
                self.chase_cd = self.chase_cd.max(self.cursor_cd);
                if self.activity == Activity::Play {
                    self.activity = Activity::None;
                }
                self.set_mode(Mode::Sit, 2.0);
            }
        } else {
            self.cursor_play = (self.cursor_play - dt * 0.5).max(0.0);
        }

        // Muddy paws after digging: a trail of prints that fade away.
        let walking = matches!(self.mode, Mode::Walk | Mode::Chase | Mode::Hunt | Mode::Grab | Mode::Carry);
        if walking && self.ground.is_some() {
            // Walking through a hole muddies the paws again.
            let hole_w = 7.0 * props.s;
            if self.muddy < 10 && props.marks.iter().any(|m| m.kind == MarkKind::Hole && (m.x - self.x).abs() < hole_w && (m.y - self.y).abs() < 8.0) {
                self.muddy = rng.range(15.0, 21.0) as u8;
            }
            let (dx, dy) = (self.x - self.print_from.0, self.y - self.print_from.1);
            let d = (dx * dx + dy * dy).sqrt();
            let stride = (self.half_w * 0.45).clamp(9.0, 20.0);
            if self.muddy == 0 || d > stride * 4.0 {
                self.print_from = (self.x, self.y);
            } else if d >= stride {
                // Toes point along the walk; the feet alternate either side of the path.
                let dir = ((dy.atan2(dx).to_degrees() + 90.0) / 45.0).round().rem_euclid(8.0) as u8;
                self.print_foot = !self.print_foot;
                let side = if self.print_foot { 2.5 } else { -2.5 };
                props.mark(self.x - dy / d * side, self.y + dx / d * side, MarkKind::Print(dir));
                self.muddy -= 1;
                self.print_from = (self.x, self.y);
            }
        } else {
            self.print_from = (self.x, self.y);
        }
        // Footsteps
        if walking && self.step_t <= 0.0 {
            self.step_t = if matches!(self.mode, Mode::Walk) && self.pace <= 1.6 { 0.45 } else { 0.25 };
            self.sfx(Sfx::Step);
        }

        self.perch_t -= dt;
        self.pee_t -= dt;
        self.stunt_cd -= dt;
        match self.mode {
            Mode::Drag => return,
            Mode::Air => {
                self.update_air(dt, world, inp, props, rng);
                return;
            }
            Mode::Climb if self.roam => {
                // Free-roam switched on mid-climb: let go of the wall right here.
                self.wall = None;
                self.roam_ground();
                self.set_mode(Mode::Idle, 0.5);
                return;
            }
            Mode::Climb => {
                self.update_climb(dt, world, rng);
                return;
            }
            _ => {}
        }

        // Standing on a surface from here on.
        if !self.ride(dt) {
            return;
        }
        if self.roam && self.path.is_some() && !matches!(self.mode, Mode::Crouch | Mode::Act | Mode::Kick) {
            self.follow_path(dt);
            return;
        }

        // Mood emotes
        self.mood_fx -= dt;
        if self.mood_fx <= 0.0 && !matches!(self.mode, Mode::Sleep | Mode::Hidden) {
            if self.needs.angry() {
                self.mood_fx = 3.5;
                self.spawn(Glyph::Anger, 2.0, -6.0, 0.0, -3.0, 1.2);
            } else if self.needs.dirt_level() >= 2 {
                self.mood_fx = 2.5;
                self.spawn(Glyph::Stink, -1.0, -4.0, 0.0, -5.0, 1.8);
            } else if self.needs.hungry() {
                self.mood_fx = 8.0;
                self.spawn(Glyph::Fish, -3.0, -7.0, 0.0, -4.0, 1.6);
            } else if self.brain.emo.sleepiness > 0.8 && self.activity == Activity::None && !self.ordered && rng.chance(0.5) {
                self.mood_fx = 12.0;
                if matches!(self.mode, Mode::Idle | Mode::Sit | Mode::Loaf) {
                    self.sfx(Sfx::Yawn);
                    self.play(YAWN, false, 0.0);
                }
            } else {
                self.mood_fx = 5.0;
            }
        }

        // The user is back after the pet felt lonely: surprised, wipes its tears, runs over happily.
        // Busy at a scene (desk, bed...) it only says hello.
        if self.reunion {
            self.reunion = false;
            self.reunion_hi = false;
            if !self.uses_scene() && !self.ordered && (self.calm_for_talk() || self.activity != Activity::None || self.mode == Mode::Sleep) {
                if self.activity != Activity::None {
                    self.end_activity(props, mis);
                }
                self.particles.retain(|p| p.glyph != Glyph::Drop && p.glyph != Glyph::Zed);
                self.play(REUNION, false, 0.0);
                self.after_act = AfterAct::Approach;
                return;
            }
        }

        self.hear_music(dt, props, mis, rng);
        if self.activity != Activity::None && self.run_activity(dt, inp, world, props, mis, rng) {
            return;
        }
        if self.mode == Mode::Act && self.feel_anim == FeelAnim::Cry {
            self.emit -= dt;
            if self.emit <= 0.0 {
                self.emit = 0.4;
                self.tear(rng);
                if rng.chance(0.2) {
                    self.sfx(Sfx::Sob);
                }
            }
        }

        if !self.ordered {
            self.touch(dt, inp, moved, rng);
        }

        let calm = !self.ordered && matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Loaf | Mode::Sit | Mode::Lie | Mode::Groom);
        let near = (cx - self.x).abs() < 280.0 && (cy - (self.y - self.body_h / 2.0)).abs() < 220.0;
        // Angry: hunt the cursor to snatch (a copy of) it
        if self.steal_enabled
            && !self.manual
            && self.needs.angry()
            && self.steal_cd <= 0.0
            && self.cursor_cd <= 0.0
            && (calm || self.mode == Mode::Sleep)
            && (cx - self.x).abs() < 500.0
            && (cy - self.y).abs() < 400.0
        {
            self.steal_cd = rng.range(90.0, 180.0);
            self.hunt_after_alert = true;
            self.alert();
        }
        // A fast cursor nearby startles the pet, then it gives chase
        else if self.chase_enabled
            && !self.manual
            && near
            && cursor_speed > 1400.0
            && self.chase_cd <= 0.0
            && self.cursor_cd <= 0.0
            && (calm || self.mode == Mode::Sleep)
        {
            self.particles.retain(|p| p.glyph != Glyph::Zed);
            self.brain.feel(Feel::Startled);
            self.sfx(Sfx::Startle);
            if rng.chance(0.3) {
                self.say(Topic::Startled);
            }
            self.alert();
            self.chase_cd = if self.brain.jumpy() { 10.0 } else { 6.0 };
        }
        // Smelly cursor coming close: the pet backs away from it.
        else if inp.stinky
            && calm
            && self.chase_cd <= 0.0
            && (cx - self.x).abs() < 160.0
            && (cy - (self.y - self.body_h / 2.0)).abs() < 160.0
        {
            self.chase_cd = 4.0;
            self.facing = if cx > self.x { -1.0 } else { 1.0 };
            self.spawn(Glyph::Bang, -1.0, -10.0, 0.0, 0.0, 0.5);
            self.set_mode(Mode::Walk, 1.5);
        }
        // A still cursor nearby gets pawed at
        else if calm
            && self.still_t > 2.5
            && self.play_cd <= 0.0
            && (cx - self.x).abs() < 300.0
            && cy > self.y - self.body_h * 1.6
            && cy < self.y + 5.0
        {
            self.set_mode(Mode::Swat, rng.range(5.0, 9.0));
        }

        match self.mode {
            Mode::Idle => {
                if self.timer <= 0.0 {
                    self.decide(world, props, mis, rng);
                }
            }
            Mode::Walk if self.climb_goal.is_some() => {
                let w = self.climb_goal.unwrap();
                let target = w.x as f32 + w.side as f32 * self.climb_w / 2.0;
                let sp = self.walk_speed() * 1.3;
                let reached = (target - self.x).abs() < 3.0;
                if reached {
                    let y = self.y;
                    self.start_climb(w, -1.0, y);
                } else if !self.go_toward(target, sp, dt, world, rng, 0.0, Mode::Walk) || self.timer <= 0.0 {
                    self.climb_goal = None;
                    self.set_mode(Mode::Idle, 1.0);
                }
            }
            Mode::Walk => {
                let sp = self.walk_speed() * self.pace * if self.crawl { 0.5 } else { 1.0 };
                self.walk_step(sp, dt, world, rng, 0.45);
                if self.timer <= 0.0 && self.mode == Mode::Walk {
                    if self.pace > 1.6 {
                        // Stops dead after a sprint.
                        self.set_mode(Mode::Alert, 0.3);
                    } else {
                        self.decide(world, props, mis, rng);
                    }
                }
            }
            Mode::Pee => {
                if !self.peed && self.anim > 0.4 {
                    self.peed = true;
                    let x = self.x - self.facing * self.half_w * 0.6;
                    let x = self.ground.map(|g| x.clamp(g.left as f32 + 8.0, g.right as f32 - 8.0)).unwrap_or(x);
                    props.mark(x, self.y, MarkKind::Puddle);
                    self.sfx(Sfx::Splash);
                }
                if self.timer <= 0.0 {
                    // Done: a sniff, then off it goes.
                    self.facing = -self.facing;
                    self.set_mode(Mode::Walk, rng.range(1.2, 2.5));
                }
            }
            Mode::Roll => {
                if let Some(g) = self.ground {
                    let (l, r) = (g.left as f32 + self.half_w, g.right as f32 - self.half_w);
                    let nx = self.x + self.facing * self.body_h * 1.1 * dt;
                    if r > l && !(l..=r).contains(&nx) {
                        self.facing = -self.facing;
                    } else {
                        self.x = nx;
                    }
                }
                if self.timer <= 0.0 {
                    if std::mem::take(&mut self.dazed) {
                        self.alert();
                    } else if self.manual {
                        self.set_mode(Mode::Idle, 30.0);
                    } else {
                        self.set_mode(Mode::Happy, 0.8);
                    }
                }
            }
            Mode::Loaf | Mode::Lie => {
                if self.timer <= 0.0 {
                    if rng.chance(0.4) && !self.manual {
                        self.set_mode(Mode::Sleep, rng.range(10.0, 30.0));
                    } else {
                        self.decide(world, props, mis, rng);
                    }
                }
            }
            Mode::Sit => {
                if self.timer <= 0.0 {
                    if !self.human && rng.chance(0.3) {
                        self.set_mode(Mode::Groom, rng.range(2.0, 4.0));
                    } else {
                        self.decide(world, props, mis, rng);
                    }
                }
            }
            Mode::Groom => {
                if self.timer <= 0.0 {
                    self.set_mode(Mode::Sit, rng.range(1.5, 3.0));
                }
            }
            Mode::Sleep => {
                self.emit -= dt;
                if self.emit <= 0.0 {
                    self.emit = 1.4;
                    self.spawn(Glyph::Zed, 1.0, -3.0, 4.0, -5.0, 2.4);
                }
                if self.timer <= 0.0 {
                    if self.bedtime {
                        // Dozed off outside its bed: sleeps right there until morning.
                        self.timer = 20.0;
                    } else {
                        self.wake_up();
                    }
                }
            }
            Mode::Happy => {
                self.emit_hearts(dt, rng);
                if self.timer <= 0.0 {
                    self.set_mode(Mode::Idle, rng.range(1.0, 2.5));
                }
            }
            Mode::Alert => {
                if self.timer <= 0.0 {
                    if self.hunt_after_alert {
                        self.hunt_after_alert = false;
                        self.set_mode(Mode::Hunt, 7.0);
                    } else if self.chase_enabled && self.cursor_cd <= 0.0 && self.chase_cd > 0.0 {
                        self.set_mode(Mode::Chase, rng.range(3.0, 5.0));
                    } else {
                        self.set_mode(Mode::Idle, 1.0);
                    }
                }
            }
            // Free-roaming: runs straight at the cursor, up and down too, until it gets there.
            Mode::Chase if self.roam => {
                let (dx, dy) = (cx - self.x, cy + self.body_h * 0.5 - self.y);
                let d = dx.hypot(dy);
                if d < 14.0 {
                    self.roam_yaw = None;
                    self.set_mode(Mode::Happy, 1.2);
                } else if self.timer <= 0.0 {
                    self.roam_yaw = None;
                    self.set_mode(Mode::Idle, rng.range(1.0, 2.0));
                } else {
                    self.path = None;
                    let k = (self.run_speed() * dt / d).min(1.0);
                    self.x += dx * k;
                    self.y += dy * k;
                    self.face_move(dx, dy);
                    self.roam_yaw = Some(dy.atan2(dx));
                    self.roam_ground();
                }
            }
            Mode::Chase => {
                let dx = cx - self.x;
                if dx.abs() < 14.0 {
                    // Arrived: pounce if the cursor is above, otherwise act cute.
                    if cy < self.y - 30.0 && cy > self.y - 320.0 {
                        self.jump_to(cx, cy + self.body_h * 0.6);
                    } else {
                        self.set_mode(Mode::Happy, 1.2);
                    }
                } else {
                    self.facing = dx.signum();
                    let sp = self.run_speed();
                    if !self.walk_step(sp, dt, world, rng, 0.0) || self.timer <= 0.0 {
                        self.set_mode(Mode::Idle, rng.range(1.0, 2.0));
                    }
                }
            }
            Mode::Hunt => self.do_hunt(dt, inp, world, props, rng),
            Mode::Grab => self.do_grab(dt, world, props, rng),
            Mode::Swat => {
                let dx = cx - self.x;
                if self.still_t == 0.0 || self.timer <= 0.0 {
                    self.play_cd = rng.range(15.0, 30.0);
                    self.set_mode(Mode::Sit, 2.0);
                } else if dx.abs() > self.half_w * 0.9 {
                    self.swat_moving = true;
                    let sp = self.walk_speed() * 1.5;
                    if !self.go_toward(cx - dx.signum() * self.half_w * 0.6, sp, dt, world, rng, 0.0, Mode::Swat) {
                        self.set_mode(Mode::Sit, 2.0);
                    }
                } else {
                    self.swat_moving = false;
                    self.facing = if dx.abs() > 1.0 { dx.signum() } else { self.facing };
                    // Now and then a paw "knocks the cursor away" (a copy flies off; the real one stays).
                    if props.cursor.is_none() && self.cursor_cd <= 0.0 && rng.chance(dt * 0.12) {
                        let mut c = FakeCursor::held(cx, cy);
                        c.throw(self.facing * rng.range(350.0, 550.0), -rng.range(200.0, 380.0));
                        props.cursor = Some(c);
                        self.sfx(Sfx::Play);
                        self.play_cd = rng.range(20.0, 40.0);
                        self.set_mode(Mode::Happy, 1.0);
                    }
                }
            }
            Mode::Beg => self.do_beg(dt, inp, world, props, rng),
            Mode::Corner => self.do_corner(dt, rng),
            Mode::Poop => {
                if self.timer <= 0.0 {
                    if props.poops.len() < 5 {
                        let x = self.x - self.facing * self.half_w * 0.9;
                        let x = self.ground.map(|g| x.clamp(g.left as f32 + 6.0, g.right as f32 - 6.0)).unwrap_or(x);
                        props.poops.push(Poop::new(x, self.y));
                    }
                    self.sfx(Sfx::Drop);
                    self.play(SCRATCH_LITTER, false, 0.0);
                    self.after_act = AfterAct::WalkAway;
                }
            }
            // Activity-only poses; if one ends up here, go back to idle.
            Mode::Eat | Mode::Work | Mode::Crouch | Mode::Kick | Mode::Watch | Mode::Carry | Mode::Hidden => {
                if self.timer <= 0.0 {
                    self.set_mode(Mode::Idle, 0.5);
                }
            }
            Mode::Sulk => {
                self.emit -= dt;
                if self.emit <= 0.0 {
                    self.emit = 0.5;
                    // Tears roll down from the eye.
                    self.tear(rng);
                }
                if self.timer <= 0.0 {
                    self.set_mode(Mode::Sit, 2.0);
                }
            }
            Mode::Act => {
                if self.seq_done() || (self.seq_loop && self.timer <= 0.0) {
                    self.waking = false;
                    match std::mem::replace(&mut self.after_act, AfterAct::Idle) {
                        AfterAct::Idle => self.set_mode(Mode::Idle, rng.range(0.6, 1.5)),
                        AfterAct::WalkAway => {
                            self.facing = -self.facing;
                            self.set_mode(Mode::Walk, 2.0);
                        }
                        AfterAct::Approach => self.start_play(PlayKind::Approach, props, mis),
                        AfterAct::Hole => {
                            let (hx, hy) = (self.x + self.facing * self.half_w * 0.7, self.y);
                            props.mark(hx, hy, MarkKind::Hole);
                            self.muddy = rng.range(15.0, 21.0) as u8;
                            self.facing = -self.facing;
                            self.pace = 1.2;
                            // Long enough to leave the whole trail of muddy prints.
                            self.set_mode(Mode::Walk, rng.range(7.0, 9.0));
                            if self.roam {
                                let dx = self.facing * rng.range(400.0, 700.0);
                                self.start_path(self.x + dx, self.y + rng.range(-150.0, 150.0));
                            }
                        }
                    }
                }
            }
            Mode::Air | Mode::Drag | Mode::Climb => {}
        }
    }

    fn emit_hearts(&mut self, dt: f32, rng: &mut Rng) {
        self.emit -= dt;
        if self.emit <= 0.0 {
            self.emit = 1.6;
            if !self.particles.iter().any(|p| p.glyph == Glyph::Heart) {
                let x = rng.range(-8.0, 3.0);
                let vx = rng.range(-4.0, 4.0);
                self.spawn(Glyph::Heart, x, -4.0, vx, -12.0, 1.3);
            }
        }
    }

    /// Angry: run to the cursor and snatch a copy of it (or pounce if it is up high).
    fn do_hunt(&mut self, dt: f32, inp: &Input, world: &World, props: &mut Props, rng: &mut Rng) {
        let (cx, cy) = inp.cursor;
        let dx = cx - self.x;
        if self.timer <= 0.0 {
            self.roam_yaw = None;
            self.set_mode(Mode::Idle, 1.0);
            return;
        }
        self.swat_moving = true;
        let head_lo = self.y - self.body_h * 1.3;
        let below_head = dx.abs() < self.half_w * 0.7;
        if below_head && cy > head_lo && cy < self.y + 10.0 && !inp.buttons {
            self.roam_yaw = None;
            self.facing = rng.sign();
            props.cursor = Some(FakeCursor::held(cx, cy));
            self.sfx(Sfx::Hiss);
            self.set_mode(Mode::Grab, rng.range(1.2, 2.0));
            return;
        }
        if self.roam {
            // Free-roaming: runs straight at the cursor, up and down too.
            let dy = cy + self.body_h * 0.5 - self.y;
            let d = dx.hypot(dy).max(1.0);
            self.path = None;
            let k = (self.run_speed() * 1.1 * dt / d).min(1.0);
            self.x += dx * k;
            self.y += dy * k;
            self.face_move(dx, dy);
            self.roam_yaw = Some(dy.atan2(dx));
            self.roam_ground();
            return;
        }
        if below_head {
            if cy < head_lo && cy > self.y - 330.0 {
                self.jump_to(cx, cy + self.body_h * 0.6);
            } else {
                // Straight above out of reach, or below its ledge: glares at it from here
                // instead of turning back and forth on the spot.
                self.swat_moving = false;
            }
            return;
        }
        self.facing = dx.signum();
        let sp = self.run_speed() * 1.1;
        if !self.walk_step(sp, dt, world, rng, 0.0) {
            self.set_mode(Mode::Idle, 1.0);
        }
    }

    /// Runs off with the cursor copy, then throws it as far as it can: into the bottom corner
    /// of the screen farthest from it.
    fn do_grab(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        let sp = self.run_speed() * 0.8;
        if !self.walk_step(sp, dt, world, rng, 0.0) {
            self.facing = -self.facing;
        }
        if self.timer <= 0.0 {
            if let Some(c) = &mut props.cursor {
                let (vx, vy) = match world.monitor_at(c.x as i32, c.y as i32) {
                    Some(m) => {
                        let (l, r) = (m.work.left as f32 + 12.0, m.work.right as f32 - 24.0);
                        let tx = if c.x - l > r - c.x { l } else { r };
                        self.facing = (tx - self.x).signum();
                        throw_to(c.x, c.y, tx, m.work.bottom as f32, -rng.range(650.0, 900.0))
                    }
                    None => (self.facing * rng.range(500.0, 800.0), -rng.range(400.0, 650.0)),
                };
                c.throw(vx, vy);
            }
            self.sfx(Sfx::Drop);
            self.needs.bump(12.0); // anger vented
            self.set_mode(Mode::Sit, 2.0);
        }
    }

    /// Walks slowly to the nearest end of what it stands on (a screen corner on the taskbar, a
    /// window corner on a window). Once there: the way back in (+1 right), else None.
    fn to_corner(&mut self, dt: f32) -> Option<f32> {
        let g = self.ground?;
        if self.corner_hunt && !self.roam && (g.hwnd != 0 || g.perch) {
            // Off this window first: out over its nearer edge, then down to the floor.
            self.swat_moving = true;
            self.facing = if self.x - g.left as f32 <= g.right as f32 - self.x { -1.0 } else { 1.0 };
            let sp = self.walk_speed();
            self.x += self.facing * sp * dt;
            if self.x < g.left as f32 || self.x > g.right as f32 {
                self.fall_keep(self.facing * sp, -80.0);
            }
            return None;
        }
        let (l, r) = (g.left as f32 + self.half_w + 2.0, g.right as f32 - self.half_w - 2.0);
        let corner = if self.roam || r <= l {
            self.x
        } else if self.x - l <= r - self.x {
            l
        } else {
            r
        };
        let inward = if r <= l || corner < (l + r) / 2.0 { 1.0 } else { -1.0 };
        let gap = corner - self.x;
        if gap.abs() > 2.0 {
            self.swat_moving = true;
            self.facing = gap.signum();
            let sp = self.walk_speed() * 0.8;
            self.x += gap.clamp(-sp * dt, sp * dt);
            return None;
        }
        self.swat_moving = false;
        self.corner_hunt = false;
        Some(inward)
    }

    /// Sits in its corner (see `Mode::Corner`) until the time is up.
    fn do_corner(&mut self, dt: f32, rng: &mut Rng) {
        let Some(inward) = self.to_corner(dt) else {
            self.timer = self.timer.max(1.0);
            if self.ground.is_none() && self.mode == Mode::Corner {
                self.set_mode(Mode::Idle, 0.5);
            }
            return;
        };
        self.facing = if self.corner_sad || self.corner_chill { inward } else { -inward };
        self.emit -= dt;
        if self.emit <= 0.0 {
            if self.corner_chill {
                self.emit = rng.range(2.5, 5.0);
                self.spawn(Glyph::Note, 2.0, -6.0, 0.0, -2.0, 1.6);
            } else if self.corner_sad {
                self.emit = rng.range(1.5, 3.0);
                self.tear(rng);
                if rng.chance(0.15) {
                    self.sfx(if self.human { Sfx::Sob } else { Sfx::MeowSad });
                }
            } else {
                self.emit = rng.range(3.0, 6.0);
                self.spawn(Glyph::Anger, 2.0, -6.0, 0.0, -3.0, 1.2);
                if rng.chance(0.3) {
                    self.sfx(if self.human { Sfx::Hum } else { Sfx::Hiss });
                }
            }
        }
        if self.timer <= 0.0 {
            self.set_mode(Mode::Sit, 2.0);
        }
    }

    /// Hungry: walks slowly to the nearest corner of what it stands on (a screen corner on the
    /// taskbar, a window corner on a window), puts its empty bowl down in front and sits there
    /// begging until it is fed.
    fn do_beg(&mut self, dt: f32, _inp: &Input, _world: &World, props: &mut Props, rng: &mut Rng) {
        if !self.needs.begging() {
            if props.bowl.as_ref().is_some_and(|b| b.food <= 0.0 && b.fade.is_none()) {
                props.bowl = None;
            }
            self.beg_cd = rng.range(20.0, 40.0);
            self.set_mode(Mode::Sit, 2.0);
            return;
        }
        // Stays until fed.
        self.timer = self.timer.max(1.0);
        let Some(g) = self.ground else { return };
        if props.bowl.is_none() {
            props.bowl = Some(Bowl::empty_held(self.x, self.y));
        }
        // The bowl was taken away: waits while it is carried or falling, then fetches it.
        if let Some(b) = props.bowl.as_mut().filter(|b| !b.held && b.food <= 0.0) {
            if b.dragged || b.falling() {
                self.swat_moving = false;
                self.facing = if b.x >= self.x { 1.0 } else { -1.0 };
                return;
            }
            let reach = self.half_w + props.s * 4.0;
            let gap = b.x - self.x;
            let same_floor = self.roam || (b.ground_y - g.y as f32).abs() <= 4.0;
            let far = gap.abs() > self.half_w * 2.0 + props.s * 20.0;
            if same_floor && (far || self.fetching) && gap.abs() > reach + 2.0 {
                self.swat_moving = true;
                self.fetching = true;
                self.facing = gap.signum();
                let sp = self.walk_speed() * 0.8;
                self.x += (gap - gap.signum() * reach).clamp(-sp * dt, sp * dt);
                if self.roam {
                    let dy = b.ground_y - self.y;
                    self.y += dy.clamp(-sp * dt, sp * dt);
                }
                return;
            }
            // Out of reach on another surface (its window moved): takes it along anyway.
            if self.fetching || !same_floor {
                b.held = true;
                self.fetching = false;
            }
        }
        self.emit -= dt;
        if self.emit <= 0.0 {
            self.emit = 3.0;
            self.spawn(Glyph::Fish, -3.0, -7.0, 0.0, -4.0, 1.6);
        }
        let Some(inward) = self.to_corner(dt) else { return };
        self.facing = inward;
        if let Some(b) = props.bowl.as_mut().filter(|b| b.held) {
            b.held = false;
            b.x = (self.x + inward * (self.half_w + props.s * 6.0)).clamp(g.left as f32, g.right as f32);
            b.y = g.y as f32;
            b.ground_y = g.y as f32;
            self.sfx(if self.human { Sfx::Sad } else { Sfx::MeowSad });
        } else if rng.chance(dt / 15.0) {
            self.sfx(if self.human { Sfx::Sad } else { Sfx::MeowSad });
        }
    }

    /// Returns true if the activity drove the pet this tick.
    fn run_activity(&mut self, dt: f32, inp: &Input, world: &World, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) -> bool {
        // Short actions still playing
        match self.mode {
            Mode::Alert | Mode::Kick if self.timer > 0.0 => return true,
            Mode::Happy if self.timer > 0.0 => {
                self.emit_hearts(dt, rng);
                return true;
            }
            Mode::Crouch => {
                if self.timer <= 0.0 {
                    let (tx, ty) = self.pounce;
                    self.caught = false;
                    let act = self.activity;
                    self.jump_to(tx, ty);
                    self.activity = act;
                    self.act_cd = 0.7;
                }
                return true;
            }
            _ => {}
        }
        let together = match self.activity {
            Activity::Game | Activity::Ball | Activity::Toy => true,
            Activity::Play => matches!(self.play_kind, PlayKind::Laser | PlayKind::Movie),
            _ => false,
        };
        if together {
            self.brain.like(dt * TOGETHER_FONDNESS);
        }
        let Some(g) = self.ground else { return false };
        // The scene's window closed or moved off: give up.
        if props.scene.is_none() && self.uses_scene() && self.phase > PH_GO {
            self.end_activity(props, mis);
            return false;
        }
        match self.activity {
            Activity::None => return false,
            Activity::Feed if self.human => self.do_dine(dt, world, props, rng),
            Activity::Feed => self.do_feed(dt, g, world, props, rng),
            Activity::Work => self.do_work(dt, world, props, rng),
            Activity::Ball => self.do_ball(dt, inp.cursor, world, props, rng),
            Activity::Toy => self.do_toy(dt, world, props, rng),
            Activity::Mischief => self.do_mischief(dt, world, mis, rng),
            Activity::Bath if self.human => self.do_tub(dt, world, props, rng),
            Activity::Bath => self.do_basin(dt, inp, world, props, rng),
            Activity::Wc => self.do_wc(dt, g, world, props, rng),
            Activity::Game => self.do_game(dt, world, rng),
            Activity::Sleep if self.human => self.do_bed(dt, world, props, rng),
            Activity::Sleep => self.do_pet_bed(dt, world, props, rng),
            Activity::Exercise => self.do_exercise(dt, world, props, rng),
            Activity::Gaming => self.do_gaming(dt, world, props, rng),
            Activity::Play => self.do_play(dt, inp, world, props, rng),
            Activity::Beauty => self.do_beauty(dt, world, props, rng),
            Activity::Social => self.do_social(dt, world, props, mis, rng),
            Activity::Dance => self.do_dance(dt, props, rng),
        }
        true
    }

    /// Starts something with the other pet (the app pairs the two pets up).
    pub fn start_social(&mut self, s: Social, props: &mut Props, mis: &mut Mischief) {
        self.begin_activity(Activity::Social, props, mis);
        self.social = s;
        self.phase = 0;
        self.phase_t = 0.0;
    }

    /// Where it holds things in its mouth (screen px).
    pub fn mouth(&self) -> (f32, f32) {
        (self.x + self.facing * self.half_w * 0.6, self.y - self.body_h * 0.45)
    }

    /// The user pulled the mouse pointer out of its mouth: it lets go and runs after it.
    pub fn cursor_snatched(&mut self, props: &mut Props) {
        if self.activity != Activity::Play || self.play_kind != PlayKind::CarryCursor || self.phase != PH_MAIN {
            return;
        }
        self.carry_left = self.phase_t;
        props.cursor = None;
        self.phase = PH_CHASE;
        self.phase_t = CHASE_BACK;
        self.path = None;
        self.sfx(Sfx::Startle);
        self.spawn(Glyph::Bang, 2.0, -9.0, 0.0, -2.0, 0.9);
        self.say(Topic::Annoyed);
    }

    /// Starts chasing the laser dot (when the pointer is on).
    pub fn chase_laser(&mut self, props: &mut Props, mis: &mut Mischief) {
        if self.human || (self.activity == Activity::Play && self.play_kind == PlayKind::Laser) {
            return;
        }
        self.begin_activity(Activity::Play, props, mis);
        self.play_kind = PlayKind::Laser;
        self.toy_cd = 0.0;
    }

    /// The user moved the furniture it was using: walk over to it again.
    pub fn scene_moved(&mut self) {
        if self.uses_scene() {
            self.phase = PH_GO;
            self.sink_to = 0.0;
            self.path = None;
            if !matches!(self.mode, Mode::Air | Mode::Drag) {
                self.set_mode(Mode::Idle, 0.3);
            }
        }
    }

    /// Runs after the red dot; pounces when it is under its paws.
    fn do_laser(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        let Some((dx_, dy_)) = props.laser.as_ref().and_then(|l| l.dot) else {
            // The dot went out: look about for it a moment, then give up.
            self.toy_cd += dt;
            if self.toy_cd > 2.0 {
                self.activity = Activity::None;
                self.set_mode(Mode::Sit, 1.5);
            } else {
                self.ensure(Mode::Watch);
            }
            return;
        };
        self.toy_cd = 0.0;
        if self.act_t > 60.0 {
            self.activity = Activity::None;
            self.set_mode(Mode::Happy, 1.0);
            return;
        }
        if self.mode == Mode::Swat && self.timer > 0.0 {
            return;
        }
        let dx = dx_ - self.x;
        if dx.abs() > 1.0 {
            self.facing = dx.signum();
        }
        let reach = self.half_w * 0.9;
        if self.roam {
            if dx.abs() < reach && (dy_ - self.y).abs() < self.body_h * 0.6 {
                self.path = None;
                self.set_mode(Mode::Swat, 0.35);
                if rng.chance(0.3) {
                    self.sfx(Sfx::Play);
                }
            } else {
                // Short dashes after the dot: a new path whenever it got away.
                let stale = self.path.is_none_or(|p| (p.b.0 - dx_).abs() + (p.b.1 - dy_).abs() > 40.0);
                if stale {
                    self.path = None;
                    self.pace = 2.0;
                    self.roam_to(dx_ - self.facing * reach * 0.5, dy_);
                }
            }
            return;
        }
        // On a ledge: only a dot at the pet's own level can be caught; others are stared at.
        if (dy_ - self.y).abs() < self.body_h * 0.8 {
            if dx.abs() < reach {
                self.set_mode(Mode::Swat, 0.35);
                if rng.chance(0.3) {
                    self.sfx(Sfx::Play);
                }
            } else {
                self.go_toward(dx_, self.run_speed(), dt, world, rng, 0.0, Mode::Chase);
            }
        } else {
            self.ensure(Mode::Watch);
        }
    }

    /// Where a lead is held or tied: the person's hand or the animal's collar (screen px).
    pub fn lead_point(&self) -> (f32, f32) {
        if self.human {
            (self.x + self.facing * self.half_w * 0.75, self.y - self.body_h * 0.42)
        } else {
            (self.x + self.facing * self.half_w * 0.45, self.y - self.body_h * 0.62)
        }
    }

    /// On a dog walk, leading or on the lead.
    pub fn dog_walk(&self) -> bool {
        matches!(self.social(), Some(Social::Lead(Outing::Dog) | Social::Tag(Outing::Dog)))
    }

    /// Faces the way it moves (dx, dy), but keeps its side while the move is nearly straight up
    /// or down, so it does not flip back and forth.
    fn face_move(&mut self, dx: f32, dy: f32) {
        if dx.abs() > 0.2 && dx.abs() > dy.abs() * 0.25 {
            self.facing = dx.signum();
        }
    }

    /// Walks straight toward (tx, ty) (along its ledge unless roaming); true once there or stuck.
    fn step_to(&mut self, tx: f32, ty: f32, speed: f32, dt: f32, world: &World, rng: &mut Rng) -> bool {
        if !self.roam {
            if (tx - self.x).abs() < 3.0 {
                return true;
            }
            return !self.go_toward(tx, speed, dt, world, rng, 0.0, Mode::Walk);
        }
        let (dx, dy) = (tx - self.x, ty - self.y);
        let d = (dx * dx + dy * dy).sqrt();
        if d < 3.0 {
            self.roam_yaw = None;
            return true;
        }
        let k = (speed * dt / d).min(1.0);
        self.x += dx * k;
        self.y += dy * k;
        self.face_move(dx, dy);
        self.roam_yaw = Some(dy.atan2(dx));
        self.ensure(Mode::Walk);
        self.roam_ground();
        false
    }

    /// Goes to stand `dist` from the other one, on the side it is on; true once there.
    fn meet(&mut self, b: &Buddy, dist: f32, dt: f32, world: &World, rng: &mut Rng) -> bool {
        if self.act_t > 8.0 || (!self.roam && (b.y - self.y).abs() > 8.0) {
            return true;
        }
        let side = if self.x < b.x { -1.0 } else { 1.0 };
        let ty = if self.roam { b.y } else { self.y };
        self.step_to(b.x + side * dist, ty, self.walk_speed() * 1.1, dt, world, rng)
    }

    /// Somewhere a few hundred px off, toward the side with more room.
    fn stroll_target(&self, rng: &mut Rng) -> (f32, f32) {
        let ([l, t, r, b], roam) = match (self.roam, self.ground) {
            (false, Some(g)) => ([g.left as f32, self.y, g.right as f32, self.y], false),
            _ => (self.roam_area, true),
        };
        let (l, r) = (l + self.half_w * 3.0, (r - self.half_w * 3.0).max(l + self.half_w * 3.0));
        let dir = if self.x - l > r - self.x { -1.0 } else { 1.0 };
        let tx = (self.x + dir * rng.range(280.0, 560.0)).clamp(l, r);
        let ty = if roam { (self.y + rng.range(-160.0, 160.0)).clamp(t + self.body_h, b) } else { self.y };
        (tx, ty)
    }

    /// Idle enough to start something new with the other pet.
    pub fn calm(&self) -> bool {
        !self.ordered && matches!(self.mode, Mode::Idle | Mode::Walk | Mode::Sit | Mode::Loaf | Mode::Lie | Mode::Groom)
    }

    /// Doing nothing that a fight or a kiss may not break off.
    pub fn at_ease(&self) -> bool {
        self.activity == Activity::None && self.ground.is_some() && !self.manual && (self.calm() || matches!(self.mode, Mode::Happy | Mode::Alert))
    }

    pub fn set_happy(&mut self, t: f32) {
        self.set_mode(Mode::Happy, t);
    }

    /// Queues a speech line.
    pub fn say_topic(&mut self, t: Topic) {
        self.say(t);
    }

    /// What standing right next to `b` leads to: two animals fight, a man and a woman kiss.
    pub fn drawn_to(&self, b: &Buddy) -> Option<Social> {
        if (b.x - self.x).abs() > (self.half_w + b.half_w) * 1.35 || (b.y - self.y).abs() > self.body_h * 0.6 {
            return None;
        }
        match (self.human, b.human) {
            (false, false) => Some(Social::Fight),
            (true, true) if self.female != b.female => Some(Social::Kiss),
            _ => None,
        }
    }

    /// What it is doing with the other pet, if anything.
    pub fn social(&self) -> Option<Social> {
        (self.activity == Activity::Social).then_some(self.social)
    }

    /// On a visit to a yard: it got there and starts what it came for.
    pub fn visit_there(&self) -> bool {
        matches!(self.social(), Some(Social::Visit(_))) && self.phase > 0
    }

    fn visiting(&self) -> Option<Visiting> {
        match self.social() {
            Some(Social::Visit(v)) => Some(v),
            _ => None,
        }
    }

    /// Sitting on an animal's back.
    pub fn astride(&self) -> bool {
        self.visiting() == Some(Visiting::Ride) && self.phase > 0 && !matches!(self.mode, Mode::Drag | Mode::Air)
    }

    /// Has the animal it ran after in its hands or mouth.
    pub fn carrying_animal(&self) -> bool {
        self.visiting() == Some(Visiting::Catch) && self.phase > 1
    }

    /// The animal it runs after is worn out and lets itself be caught.
    pub fn catching(&self) -> bool {
        self.visiting() == Some(Visiting::Catch) && self.phase == 1 && self.phase_t < VISIT_TIRED
    }

    /// Where it holds an animal: in a person's arms, else in the mouth.
    pub fn arms(&self) -> (f32, f32) {
        if self.human { (self.x + self.facing * self.half_w * 0.6, self.y - self.body_h * 0.4) } else { self.mouth() }
    }

    /// Put on an animal by the mouse: starts right with it, on its ledge or, when it `climbs`,
    /// wherever that is on the screen.
    pub fn begin_there(&mut self, what: Visiting, climbs: bool, props: &mut Props, mis: &mut Mischief) {
        if climbs {
            self.roam = true;
            self.roam_ground();
        }
        self.set_mode(Mode::Idle, 0.0);
        self.start_social(Social::Visit(what), props, mis);
        (self.phase, self.phase_t) = if what == Visiting::Catch { (2, VISIT_CARRY) } else { (1, VISIT_LONG) };
        self.stroll_to = (self.x, self.y);
        self.sfx(Sfx::Happy);
    }

    /// Carried by an animal: sits at (`x`, `y`) facing `face`.
    pub fn sit_on(&mut self, x: f32, y: f32, face: f32) {
        (self.x, self.y, self.facing) = (x, y, face);
        self.path = None;
        self.roam_yaw = None;
    }

    /// Strolls about, standing still for a while between two walks.
    fn amble(&mut self, dt: f32, world: &World, rng: &mut Rng) {
        if self.sub == 0 {
            let (x, y) = self.stroll_to;
            if self.step_to(x, y, self.walk_speed() * 0.9, dt, world, rng) {
                self.sub = 1;
                self.pause_t = rng.range(1.0, 2.5);
                self.hearts(1, rng);
            }
        } else {
            self.roam_yaw = None;
            self.ensure(Mode::Idle);
            self.pause_t -= dt;
            if self.pause_t <= 0.0 {
                self.sub = 0;
                self.stroll_to = self.stroll_target(rng);
            }
        }
    }

    /// Goes up to the animal (or the front of its yard) and strokes it, runs after it or feeds
    /// everyone; the app moves the animals along.
    #[allow(clippy::too_many_arguments)]
    fn do_visit(&mut self, what: Visiting, b: &Buddy, dt: f32, world: &World, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        let dx = b.x - self.x;
        if self.phase == 0 {
            if self.act_t > 40.0 {
                self.end_activity(props, mis);
                return;
            }
            let gap = if what == Visiting::Tend { 0.0 } else { (self.half_w + b.half_w) * 0.9 };
            let (l, r) = match self.ground {
                Some(g) if !self.roam => (g.left as f32, g.right as f32),
                _ => (self.roam_area[0], self.roam_area[2]),
            };
            let (l, r) = (l + self.half_w, r - self.half_w);
            // On the side it comes from, unless there is no room between the animal and the edge.
            let mut side = if dx > 0.0 { -1.0 } else { 1.0 };
            if !(l..=r).contains(&(b.x + side * gap)) {
                side = -side;
            }
            let to = (b.x + side * gap).clamp(l, r.max(l));
            let ty = if self.roam { b.y.max(self.roam_area[1] + self.body_h) } else { self.y };
            let far = (to - self.x).abs() > 260.0;
            let runs = matches!(what, Visiting::Chase | Visiting::Catch);
            let speed = if runs || far { self.run_speed() * 0.6 } else { self.walk_speed() * 1.2 };
            let near = (to - self.x).hypot(ty - self.y);
            if near > 8.0 && !(runs && near < 60.0) {
                let _ = self.step_to(to, ty, speed, dt, world, rng);
                return;
            }
            self.roam_yaw = None;
            if dx.abs() > 1.0 {
                self.facing = dx.signum();
            }
            self.phase = 1;
            self.phase_t = match what {
                Visiting::Ride | Visiting::Walk => VISIT_LONG,
                Visiting::Catch => VISIT_RUN,
                _ => VISIT_CHASE,
            };
            match what {
                Visiting::Pat => {
                    self.play(if self.human { STROKE } else { SNIFF }, false, 0.0);
                    self.sfx(if self.human { Sfx::Happy } else { Sfx::Meow });
                    self.hearts(1, rng);
                }
                Visiting::Chase | Visiting::Catch => self.sfx(Sfx::Play),
                Visiting::Ride | Visiting::Walk => {
                    self.sfx(Sfx::Happy);
                    self.stroll_to = self.stroll_target(rng);
                }
                Visiting::Tend => self.play(SCATTER, false, 0.0),
            }
            return;
        }
        let over = if !matches!(what, Visiting::Pat | Visiting::Tend) { self.phase_t <= 0.0 } else { self.act_over() };
        if over {
            self.roam_yaw = None;
            self.brain.feel(Feel::Novelty);
            self.needs.bump(4.0);
            self.end_activity(props, mis);
            self.set_mode(Mode::Happy, 1.0);
            return;
        }
        match what {
            Visiting::Ride => {
                self.ensure(Mode::Idle);
                if rng.chance(dt / 6.0) {
                    self.hearts(1, rng);
                }
            }
            Visiting::Walk => self.amble(dt, world, rng),
            Visiting::Catch if self.phase > 1 => self.amble(dt, world, rng),
            Visiting::Catch if self.catching() && dx.abs() < (self.half_w + b.half_w) * 0.9 && (b.y - self.y).abs() < self.body_h * 0.8 => {
                (self.phase, self.phase_t, self.sub) = (2, VISIT_CARRY, 1);
                self.pause_t = 1.5;
                self.sfx(Sfx::Happy);
                self.hearts(2, rng);
            }
            _ => {}
        }
        if what == Visiting::Chase || (what == Visiting::Catch && self.phase == 1) {
            if dx.abs() > (self.half_w + b.half_w) * 0.8 || (self.roam && (b.y - self.y).abs() > self.body_h * 0.5) {
                let ty = if self.roam { b.y } else { self.y };
                let _ = self.step_to(b.x, ty, self.run_speed() * 0.45, dt, world, rng);
                self.ensure(Mode::Chase);
            } else {
                // Right behind it: lets it get away again.
                self.ensure(Mode::Watch);
            }
        }
    }

    fn do_social(&mut self, dt: f32, world: &World, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        let Some(b) = self.buddy else {
            self.end_activity(props, mis);
            return;
        };
        let dx = b.x - self.x;
        let gap = self.half_w + b.half_w;
        let level = (b.y - self.y).abs() < 8.0;
        let face = |p: &mut Pet| {
            if dx.abs() > 1.0 {
                p.facing = dx.signum();
            }
        };
        match self.social {
            Social::Greet => {
                if self.act_t > 8.0 || (self.phase == 1 && self.act_over()) {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.0);
                    return;
                }
                if self.phase == 0 {
                    if level && dx.abs() > gap * 1.05 && self.act_t < 6.0 {
                        let to = b.x - dx.signum() * gap;
                        self.go_toward(to, self.walk_speed(), dt, world, rng, 0.0, Mode::Walk);
                        return;
                    }
                    face(self);
                    self.phase = 1;
                    self.hearts(2, rng);
                    if self.human {
                        self.sfx(Sfx::Happy);
                        self.spawn(Glyph::Dots, 3.0, -9.0, 0.0, -2.0, 1.4);
                        self.play(CHAT, false, 0.0);
                    } else {
                        self.sfx(Sfx::Meow);
                        self.play(SNIFF, false, 0.0);
                    }
                }
            }
            Social::Wave => {
                if self.act_t > 9.0 || (self.phase == 1 && self.act_over()) {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.0);
                    return;
                }
                if self.phase == 0 {
                    // Stops a little way off (on its own floor when the other one is elsewhere).
                    let stop = gap * 1.6;
                    if self.act_t < 6.0 {
                        let there = if self.roam { self.meet(&b, stop, dt, world, rng) } else { dx.abs() <= stop || self.go_toward(b.x - dx.signum() * stop, self.walk_speed() * 1.2, dt, world, rng, 0.0, Mode::Walk) };
                        if !there {
                            return;
                        }
                    }
                    face(self);
                    self.phase = 1;
                    self.hearts(2, rng);
                    self.sfx(if self.human { Sfx::Happy } else { Sfx::Meow });
                    self.play(GREET, false, 0.0);
                }
            }
            Social::Visit(what) => self.do_visit(what, &b, dt, world, props, mis, rng),
            Social::Chase => {
                if self.act_t > 7.0 || (level && dx.abs() < gap * 0.9) {
                    self.end_activity(props, mis);
                    self.sfx(Sfx::Play);
                    self.set_mode(Mode::Happy, 1.2);
                    return;
                }
                if level {
                    self.go_toward(b.x, self.run_speed() * 0.85, dt, world, rng, 0.0, Mode::Chase);
                } else {
                    face(self);
                    self.ensure(Mode::Watch);
                }
            }
            Social::Flee => {
                if self.act_t > 4.5 {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Sit, rng.range(2.0, 4.0));
                    return;
                }
                let away = self.x - dx.signum() * 400.0;
                if !self.go_toward(away, self.run_speed(), dt, world, rng, 0.0, Mode::Chase) {
                    // Cornered against an edge: turn and sit it out.
                    self.ensure(Mode::Sit);
                }
            }
            Social::Play => {
                let Some((tx, ty, grounded)) = b.toy else {
                    // The toy may not be out yet: wait a moment before giving up.
                    if self.act_t < 3.0 {
                        face(self);
                        self.ensure(Mode::Watch);
                        return;
                    }
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.0);
                    return;
                };
                self.toy_cd -= dt;
                if self.act_t > 60.0 {
                    self.end_activity(props, mis);
                    return;
                }
                if self.mode == Mode::Kick && self.timer > 0.0 {
                    return;
                }
                let dxt = tx - self.x;
                let near = dxt.abs() < self.half_w + 24.0 && (ty - self.y).abs() < 40.0;
                if near {
                    if dxt.abs() > 1.0 {
                        self.facing = dxt.signum();
                    }
                    if grounded && self.toy_cd <= 0.0 {
                        self.toy_cd = rng.range(0.8, 1.6);
                        self.want_kick = Some(self.facing);
                        self.sfx(Sfx::Play);
                        self.set_mode(Mode::Kick, 0.3);
                    } else {
                        self.ensure(Mode::Watch);
                    }
                    return;
                }
                if self.roam {
                    self.roam_to(tx - dxt.signum() * self.half_w, ty);
                } else if (ty - self.y).abs() < 10.0 {
                    self.go_toward(tx, self.run_speed() * 0.8, dt, world, rng, 0.0, Mode::Chase);
                } else {
                    face(self);
                    self.ensure(Mode::Watch);
                }
            }
            Social::Laser => {
                if self.act_t > 16.0 {
                    self.roam_yaw = None;
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.0);
                    return;
                }
                if let Some((tx, ty, _)) = b.toy {
                    // Turns its whole body to follow where it points the dot (up and down too).
                    let (dx, dy) = (tx - self.x, ty - (self.y - self.body_h * 0.4));
                    self.face_move(dx, dy);
                    self.roam_yaw = Some(dy.atan2(dx));
                }
                self.ensure(Mode::Sit);
            }
            Social::Lead(o) => match self.phase {
                0 => {
                    self.stroll_to = self.stroll_target(rng);
                    self.phase = 1;
                    self.emit = 0.0;
                    match o {
                        Outing::Shopping => self.say(Topic::Shopping),
                        Outing::Date => self.say(Topic::Date),
                        Outing::Dog => self.say(Topic::WalkDog),
                        Outing::Walk => self.say(Topic::Chatter),
                    }
                }
                1 => {
                    // Waits for the other one to catch up.
                    let lag = ((b.x - self.x).powi(2) + (b.y - self.y).powi(2)).sqrt();
                    if lag > gap * 3.5 && self.act_t < 20.0 {
                        face(self);
                        self.roam_yaw = None;
                        self.ensure(Mode::Idle);
                        return;
                    }
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = rng.range(1.4, 2.4);
                        match o {
                            Outing::Date => self.hearts(1, rng),
                            Outing::Walk => self.spawn(Glyph::Dots, 3.0, -9.0, 0.0, -2.0, 1.2),
                            _ => self.spawn(Glyph::Note, 3.0, -9.0, 1.0, -4.0, 1.2),
                        }
                    }
                    let (tx, ty) = self.stroll_to;
                    let sp = self.walk_speed() * 0.8;
                    if self.step_to(tx, ty, sp, dt, world, rng) || self.act_t > 30.0 {
                        self.roam_yaw = None;
                        self.phase = 2;
                        if o == Outing::Shopping {
                            // At the shops: looks around and pays.
                            self.sfx(Sfx::Coin);
                            self.play(SHOP, true, 3.5);
                        }
                    }
                }
                2 if o == Outing::Shopping && !self.act_over() => {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 0.5;
                        self.spawn(Glyph::Coin, rng.range(-4.0, 4.0), -8.0, 0.0, -6.0, 1.0);
                    }
                }
                _ => {
                    match o {
                        Outing::Shopping => {
                            self.bags_t = 40.0;
                            self.say(Topic::ShoppingDone);
                            self.spawn(Glyph::Sparkle, 2.0, -9.0, 0.0, -3.0, 1.2);
                        }
                        Outing::Date => {
                            self.sfx(Sfx::Kiss);
                            self.hearts(3, rng);
                        }
                        _ => {}
                    }
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.5);
                }
            },
            Social::Tag(o) => {
                let leading = matches!(b.social, Some(Social::Lead(_)));
                if (!leading && self.act_t > 1.0) || self.act_t > 45.0 {
                    if o == Outing::Shopping && self.human {
                        self.bags_t = 40.0;
                    }
                    self.roam_yaw = None;
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.2);
                    return;
                }
                if !self.roam && !level {
                    if self.act_t > 4.0 {
                        self.end_activity(props, mis);
                    } else {
                        face(self);
                        self.ensure(Mode::Watch);
                    }
                    return;
                }
                // Side by side; a dog on its lead trots a little ahead.
                let off = match o {
                    Outing::Dog => b.facing * gap * 1.4,
                    Outing::Date => -b.facing * gap * 0.55,
                    _ => -b.facing * gap * 0.85,
                };
                let (tx, ty) = (b.x + off, if self.roam { b.y + 3.0 } else { self.y });
                let d = ((tx - self.x).powi(2) + (ty - self.y).powi(2)).sqrt();
                if d < 4.0 {
                    self.facing = b.facing;
                    self.roam_yaw = None;
                    self.ensure(Mode::Idle);
                } else {
                    let sp = (d * 2.5).clamp(self.walk_speed() * 0.6, self.run_speed());
                    self.step_to(tx, ty, sp, dt, world, rng);
                }
                if o == Outing::Date {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = rng.range(1.6, 2.6);
                        self.hearts(1, rng);
                    }
                }
            }
            Social::Primp => {
                if self.act_t > 22.0 || (self.phase == 1 && self.act_over()) {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.0);
                    return;
                }
                if self.phase == 0 {
                    if !self.meet(&b, gap * 1.1, dt, world, rng) {
                        return;
                    }
                    self.roam_yaw = None;
                    self.facing = b.facing;
                    self.phase = 1;
                    self.say(Topic::BeautyTogether);
                    self.play(PRIMP, true, 12.0);
                }
                self.emit -= dt;
                if self.emit <= 0.0 {
                    self.emit = rng.range(0.7, 1.2);
                    let g = [Glyph::Sparkle, Glyph::Lipstick, Glyph::Comb, Glyph::Flash][rng.next_u64() as usize % 4];
                    self.spawn(g, 3.0, -8.0, 0.0, -3.0, 1.0);
                }
            }
            Social::Argue => match self.phase {
                0 => {
                    if !self.meet(&b, gap * 1.2, dt, world, rng) {
                        return;
                    }
                    self.roam_yaw = None;
                    face(self);
                    self.phase = 1;
                    self.say(Topic::Argue);
                    self.sfx(Sfx::Rant);
                    self.spawn(Glyph::Anger, 2.0, -9.0, 0.0, -2.0, 1.2);
                    self.play(ARGUE, true, rng.range(5.0, 7.0));
                }
                1 if !self.act_over() => {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 0.45;
                        let g = [Glyph::Anger, Glyph::Bang, Glyph::Dots][rng.next_u64() as usize % 3];
                        self.spawn(g, rng.range(-2.0, 6.0), rng.range(-11.0, -7.0), 0.0, -2.0, 0.8);
                    }
                    if rng.chance(dt * 0.3) {
                        self.say(Topic::Argue);
                    }
                    if rng.chance(dt * 0.4) {
                        self.sfx(if rng.chance(0.7) { Sfx::Rant } else { Sfx::Startle });
                    }
                }
                1 => {
                    let couple = b.human && b.female != self.female;
                    if couple {
                        // Lovers make up.
                        face(self);
                        self.phase = 2;
                        self.say(Topic::MakeUp);
                        self.sfx(Sfx::Kiss);
                        self.hearts(3, rng);
                        self.play(MAKE_UP, false, 0.0);
                    } else {
                        // Friends storm off in a huff.
                        self.end_activity(props, mis);
                        self.facing = -dx.signum();
                        self.spawn(Glyph::Anger, 2.0, -9.0, 0.0, -2.0, 1.2);
                        self.set_mode(Mode::Walk, 2.5);
                    }
                }
                2 if self.act_over() => {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.2);
                }
                _ => {}
            },
            Social::Hug => match self.phase {
                0 => {
                    if !self.meet(&b, gap * 0.5, dt, world, rng) {
                        return;
                    }
                    self.roam_yaw = None;
                    face(self);
                    self.phase = 1;
                    self.sfx(Sfx::Kiss);
                    self.hearts(3, rng);
                    self.play(HUG, false, 0.0);
                }
                _ if self.act_over() => {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.2);
                }
                _ => {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 0.5;
                        self.hearts(1, rng);
                    }
                }
            },
            Social::Kiss => match self.phase {
                0 => {
                    if self.female {
                        // Waits for him, turned his way.
                        if dx.abs() > gap * 0.8 && self.act_t < 8.0 {
                            face(self);
                            self.ensure(Mode::Idle);
                            return;
                        }
                    } else if !self.meet(&b, gap * 0.6, dt, world, rng) {
                        return;
                    }
                    self.roam_yaw = None;
                    face(self);
                    self.phase = 1;
                    self.emit = 0.5;
                    self.sfx(Sfx::Kiss);
                    self.hearts(1, rng);
                    self.play(if self.female { KISSED } else { KISS }, false, 0.0);
                }
                _ if self.act_over() => {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Happy, 1.2);
                }
                _ => {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 0.5;
                        self.hearts(1, rng);
                    }
                }
            },
            Social::Fight => match self.phase {
                0 => {
                    if self.roam && !self.meet(&b, gap * 0.85, dt, world, rng) {
                        return;
                    }
                    if !self.roam && level && dx.abs() > gap * 0.95 && self.act_t < 5.0 {
                        let to = b.x - dx.signum() * gap * 0.85;
                        self.go_toward(to, self.walk_speed() * 1.3, dt, world, rng, 0.0, Mode::Walk);
                        return;
                    }
                    self.roam_yaw = None;
                    face(self);
                    self.phase = 1;
                    self.emit = 0.0;
                    self.play(GROWL, true, GROWL_TIME);
                }
                1 if !self.act_over() => {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 1.1;
                        self.sfx(Sfx::Growl);
                        self.spawn(Glyph::Anger, 2.0, -9.0, 0.0, -2.0, 1.0);
                    }
                }
                1 => {
                    face(self);
                    self.phase = 2;
                    self.emit = 0.3;
                    self.sfx(Sfx::Hiss);
                    self.sfx(Sfx::Yowl);
                    for i in 0..3 {
                        self.spawn(Glyph::Puff, -4.0 + i as f32 * 3.0, -6.0, 0.0, -2.0, 0.9);
                    }
                    self.play(SCUFFLE, true, FIGHT_TIME);
                }
                2 if !self.act_over() => {
                    self.emit -= dt;
                    if self.emit <= 0.0 {
                        self.emit = 0.3;
                        let g = if rng.chance(0.5) { Glyph::Puff } else { Glyph::Anger };
                        self.spawn(g, rng.range(-6.0, 6.0), rng.range(-9.0, -3.0), rng.range(-3.0, 3.0), -2.0, 0.6);
                        if rng.chance(0.3) {
                            self.sfx(Sfx::Hiss);
                        }
                    }
                }
                2 => {
                    self.end_activity(props, mis);
                    self.set_mode(Mode::Sit, 1.0);
                }
                _ => {}
            },
        }
    }

    /// Puts the scene for `kind` on the pet's ground (or on the floor below if that is too narrow).
    fn place_scene(&mut self, kind: SceneKind, world: &World, props: &mut Props) -> bool {
        let Some(g) = self.ground else { return false };
        let s = props.s.max(Scene::fitted(kind, self.body_h));
        let (el, er) = Scene::extent(kind);
        let (l, r) = (el * s + 6.0, er * s + 6.0);
        // Best spot: the ledge the pet stands on; otherwise the closest ledge wide enough that the
        // pet can reach with one jump (anything below, or not too far above); the floor last.
        let cost = |sf: &Surface| -> Option<f32> {
            if sf.hwnd == world::PIN || ((sf.right - sf.left) as f32) < l + r {
                return None;
            }
            let here = sf.y == g.y && self.x >= sf.left as f32 - 2.0 && self.x <= sf.right as f32 + 2.0 && !g.perch;
            if here {
                return Some(0.0);
            }
            let up = g.y as f32 - sf.y as f32;
            if up > 330.0 {
                return None;
            }
            let cx = self.x.clamp(sf.left as f32 + l, (sf.right as f32 - r).max(sf.left as f32 + l));
            Some(100.0 + (cx - self.x).abs() + up.abs() * 1.5)
        };
        let Some(best) = world.surfaces.iter().filter_map(|sf| cost(sf).map(|c| (c, *sf))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1) else {
            return false;
        };
        let want = self.x + self.facing * 50.0;
        let x = want.clamp(best.left as f32 + l, (best.right as f32 - r).max(best.left as f32 + l));
        let mut scene = Scene::new(kind, x, best.y as f32, best.hwnd);
        scene.fit(self.body_h);
        props.scene = Some(scene);
        self.brain.feel(Feel::Novelty);
        true
    }

    /// Goes toward (tx, ty): walks along the same ledge, otherwise leaps diagonally straight at it
    /// (and again from wherever it lands). Returns true once there.
    /// `hwnd`: window the target stands on, if known (it may be moving while the pet walks).
    fn travel(&mut self, tx: f32, ty: f32, hwnd: Option<usize>, dt: f32, world: &World, rng: &mut Rng) -> bool {
        let Some(g) = self.ground else { return false };
        let sp = self.walk_speed() * 1.5;
        let on_it = hwnd.is_some_and(|h| h != 0 && h == g.hwnd);
        let same = (on_it || (g.y as f32 - ty).abs() <= 3.0) && tx >= g.left as f32 - 2.0 && tx <= g.right as f32 + 2.0;
        if self.roam && !same {
            self.roam_to(tx, ty);
            return false;
        }
        if same {
            if (tx - self.x).abs() <= 3.0 {
                self.x = tx;
                return true;
            }
            self.go_toward(tx, sp, dt, world, rng, 0.0, Mode::Walk);
            return false;
        }
        // Lower down: first go to the edge of this ledge, then leap out and down, so the
        // jump does not land back on the same ledge.
        let (mut tx, ty) = (tx, ty);
        if ty > g.y as f32 + 3.0 {
            let (l, r) = (g.left as f32, g.right as f32);
            let mut out = if tx < l { -1.0 } else if tx > r { 1.0 } else if tx - l < r - tx { -1.0 } else { 1.0 };
            // A ledge against the side of the screen: off the other end, where there is room to land.
            let lands = |o: f32| {
                let at = if o < 0.0 { l } else { r } + o * (self.half_w + 30.0);
                at > world.virt.left as f32 && at < world.virt.right as f32
            };
            if !lands(out) && lands(-out) {
                out = -out;
            }
            let edge = if out < 0.0 { l } else { r };
            let stand = edge - out * self.half_w * 0.3;
            if (stand - self.x).abs() > 4.0 {
                self.go_toward(stand, sp, dt, world, rng, 0.0, Mode::Walk);
                return false;
            }
            if (tx - edge) * out < self.half_w + 20.0 {
                tx = edge + out * (self.half_w + 30.0);
            }
        }
        if (tx - self.x).abs() > 1.0 {
            self.facing = (tx - self.x).signum();
        }
        let reachable = ty > g.y as f32 || self.y - ty < 380.0 || world.placed_at(ty);
        if self.act_cd <= 0.0 && reachable {
            // A short crouch, then the leap (the crouch handler in run_activity jumps to `pounce`).
            self.pounce = (tx, ty);
            self.act_cd = 1.2;
            self.set_mode(Mode::Crouch, 0.25);
        } else {
            self.ensure(Mode::Sit);
        }
        false
    }

    /// Goes to the scene spot; re-places the scene next to the pet if it cannot get there.
    fn reach_scene(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) -> bool {
        let Some((x, y, kind, hwnd)) = props.scene.as_ref().map(|s| (s.x, s.y, s.kind, s.hwnd())) else { return false };
        if self.act_t > 20.0 {
            self.act_t = 0.0;
            let keep = self.ground;
            if let Some(g) = keep {
                let mut scene = Scene::new(kind, self.x.clamp(g.left as f32, g.right as f32), g.y as f32, g.hwnd);
                scene.fit(self.body_h);
                props.scene = Some(scene);
            }
            return false;
        }
        self.travel(x, y, Some(hwnd), dt, world, rng)
    }

    /// Spot in front of the pet for a prop, kept within the current surface.
    fn spot_ahead(&mut self, g: Ground, half: f32, gap: f32) -> f32 {
        let dist = self.half_w + half + gap;
        let (lo, hi) = (g.left as f32 + half, g.right as f32 - half);
        let x = self.x + self.facing * dist;
        if x < lo || x > hi {
            self.facing = -self.facing;
        }
        (self.x + self.facing * dist).clamp(lo, hi.max(lo))
    }

    /// Walks toward target_x. Returns false if blocked.
    #[allow(clippy::too_many_arguments)]
    fn go_toward(&mut self, target_x: f32, speed: f32, dt: f32, world: &World, rng: &mut Rng, drop: f32, anim: Mode) -> bool {
        self.ensure(anim);
        let dx = target_x - self.x;
        if dx.abs() < 1.0 {
            return true;
        }
        self.facing = dx.signum();
        let sp = speed.min(dx.abs() / dt.max(0.001));
        self.walk_step(sp, dt, world, rng, drop)
    }

    fn do_game(&mut self, dt: f32, world: &World, rng: &mut Rng) {
        if self.game.hide {
            // The game draws the pet itself.
            self.ensure(Mode::Hidden);
            return;
        }
        if self.game.swing {
            self.game.swing = false;
            self.set_mode(Mode::Kick, 0.25);
            return;
        }
        if let Some(t) = self.game.target {
            if (t - self.x).abs() > 4.0 {
                let (sp, anim) = if self.game.playing {
                    (self.walk_speed() * 1.5, Mode::Walk)
                } else {
                    (self.run_speed(), Mode::Chase)
                };
                self.go_toward(t, sp, dt, world, rng, 0.0, anim);
                return;
            }
        }
        if let Some(fx) = self.game.face {
            if (fx - self.x).abs() > 1.0 {
                self.facing = (fx - self.x).signum();
            }
        }
        self.ensure(if self.game.playing {
            Mode::Work
        } else if self.game.cheer {
            Mode::Happy
        } else {
            Mode::Watch
        });
    }

    /// Humans: walk into the WC, stay hidden 5 s, come out.
    fn do_wc(&mut self, dt: f32, g: Ground, world: &World, props: &mut Props, rng: &mut Rng) {
        let half = props.wc_half();
        if props.wc.as_ref().is_none_or(|w| w.fade.is_some() || (w.y - g.y as f32).abs() > 3.0) {
            let x = self.spot_ahead(g, half, half * 2.0);
            props.wc = Some(Wc { x, y: g.y as f32, busy: false, fade: None });
        }
        let w = props.wc.as_mut().unwrap();
        if self.mode == Mode::Hidden {
            if self.timer <= 0.0 {
                w.busy = false;
                w.fade = Some(1.2);
                self.activity = Activity::None;
                self.set_mode(Mode::Happy, 1.0);
                self.sparkles(rng);
            }
            return;
        }
        if self.act_t > 25.0 {
            w.fade = Some(0.5);
            self.activity = Activity::None;
            return;
        }
        let wx = w.x;
        if (wx - self.x).abs() > 3.0 {
            let sp = self.walk_speed() * 1.6;
            self.go_toward(wx, sp, dt, world, rng, 0.0, Mode::Walk);
        } else {
            w.busy = true;
            self.set_mode(Mode::Hidden, 5.0);
        }
    }

    /// The user threw the ball by hand: the pet runs after it (a dog brings it back).
    pub fn ball_thrown(&mut self, props: &mut Props, mis: &mut Mischief) {
        if self.activity != Activity::Ball {
            let kind = props.ball.as_ref().map_or(BallKind::Ball, |b| b.kind);
            let ball = props.ball.take();
            self.start_activity(Activity::Ball, props, mis);
            self.ball_kind = kind;
            props.ball = ball;
        }
        self.touched();
        self.act_t = 0.0;
        self.fetch = 0;
        self.tussle = 0.0;
        self.brain.feel(Feel::Played);
    }

    /// Dogs fetch: grab the ball, run it to the cursor and drop it there for the next throw.
    fn fetches(&self) -> bool {
        !self.human && self.species == Species::Dog
    }

    fn do_ball(&mut self, dt: f32, cursor: (f32, f32), world: &World, props: &mut Props, rng: &mut Rng) {
        let r = props.ball_r();
        if props.ball.is_none() {
            // The ball was put away (binned): playtime is over. Only a fresh start brings one out.
            if self.act_t > 0.5 {
                self.activity = Activity::None;
                self.set_mode(Mode::Sit, 1.5);
                return;
            }
            let v = world.virt;
            let x = (self.x + self.facing * 90.0).clamp(v.left as f32 + 20.0, v.right as f32 - 20.0);
            let (y, vx, vy) = match self.ball_kind {
                BallKind::Ball => (self.y - self.body_h - 60.0, self.facing * 120.0, -200.0),
                _ => (self.y - self.body_h * 0.5, self.facing * 180.0, -80.0),
            };
            self.ball_kind = self.toy_for(self.ball_kind);
            props.ball = Some(Ball::new(x, y, vx, vy, self.ball_kind));
            self.ensure(Mode::Watch);
            return;
        }
        self.tussle_cd -= dt;
        // Rolling about on its back, batting the toy held above.
        if self.tussle > 0.0 {
            self.tussle -= dt;
            let b = props.ball.as_mut().unwrap();
            let wobble = (self.anim * 7.0).sin();
            b.ground = None;
            b.x = self.x + self.facing * self.half_w * 0.15 + wobble * self.half_w * 0.35;
            b.y = self.y - self.body_h * 0.75 - (self.anim * 9.0).sin().abs() * self.body_h * 0.25;
            b.vx = 0.0;
            b.vy = 0.0;
            b.spin += dt * 5.0 * wobble.signum();
            if self.tussle <= 0.0 || self.act_over() {
                self.tussle = 0.0;
                // Done: one good kick sends the toy flying.
                b.vx = self.facing * rng.range(250.0, 450.0);
                b.vy = -rng.range(200.0, 400.0);
                self.sfx(Sfx::Play);
                self.set_mode(Mode::Kick, 0.3);
            } else if rng.chance(dt * 1.5) {
                self.sfx(if rng.chance(0.5) { Sfx::Play } else { Sfx::Purr });
            }
            return;
        }
        // In the user's hand: watch it eagerly.
        if props.ball.as_ref().is_some_and(|b| b.held) && self.fetch != 1 {
            let (bx, by) = props.ball.as_ref().map(|b| (b.x, b.y)).unwrap();
            if (bx - self.x).abs() > 1.0 {
                self.facing = (bx - self.x).signum();
            }
            // Dangled close by: it paws at the toy in the user's hand.
            let close = (bx - self.x).abs() < self.half_w + 50.0 && by > self.y - self.body_h * 1.8 && by < self.y + 20.0;
            self.ensure(if close && !self.human {
                Mode::Swat
            } else if self.fetches() {
                Mode::Happy
            } else {
                Mode::Watch
            });
            self.act_t = self.act_t.min(5.0);
            return;
        }
        if self.fetch == 1 {
            // Carrying it in the mouth over to the cursor.
            let b = props.ball.as_mut().unwrap();
            b.held = true;
            b.ground = None;
            b.x = self.x + self.facing * self.half_w * 0.75;
            b.y = self.y - self.body_h * 0.35;
            let g = self.ground.unwrap();
            let to = cursor.0.clamp(g.left as f32 + self.half_w, g.right as f32 - self.half_w);
            self.fetch_t += dt;
            if (to - self.x).abs() < self.half_w + 20.0 || self.fetch_t > 8.0 {
                // Drop it at the user's feet and wait for the next throw.
                b.held = false;
                b.vx = 0.0;
                b.vy = -120.0;
                self.facing = if cursor.0 >= self.x { 1.0 } else { -1.0 };
                self.fetch = 2;
                self.fetch_t = 0.0;
                self.sfx(Sfx::Meow);
                self.set_mode(Mode::Happy, 1.2);
                return;
            }
            self.go_toward(to, self.run_speed() * 0.8, dt, world, rng, 0.0, Mode::Chase);
            return;
        }
        if self.fetch == 2 {
            self.fetch_t += dt;
            let b = props.ball.as_ref().unwrap();
            let moving = !b.grounded() || b.vx.abs() > 30.0;
            if moving && self.fetch_t > 1.0 {
                self.fetch = 0;
            } else if self.fetch_t < 6.0 {
                if (cursor.0 - self.x).abs() > 1.0 {
                    self.facing = (cursor.0 - self.x).signum();
                }
                if self.mode != Mode::Happy || self.timer <= 0.0 {
                    self.ensure(Mode::Sit);
                }
                if rng.chance(dt * 0.4) {
                    self.sfx(Sfx::Meow);
                }
                return;
            } else {
                // Nobody threw it: pick it up again and keep playing.
                self.fetch = 0;
            }
        }
        // Let a paw swipe or other little act play out before running off after the toy.
        if self.mode == Mode::Act && !self.act_over() && self.tussle <= 0.0 {
            return;
        }
        let limit = if self.ball_kind == BallKind::Ball { 40.0 } else { 25.0 };
        if self.act_t > limit {
            // Had enough: the toy is left lying where it is.
            self.activity = Activity::None;
            // Worn out from playing: flops down for a nap.
            if self.brain.energy < 40.0 {
                self.set_mode(Mode::Sleep, rng.range(20.0, 40.0));
            } else {
                self.set_mode(Mode::Happy, 1.2);
            }
            return;
        }
        let b = props.ball.as_mut().unwrap();
        let dx = b.x - self.x;
        // While roaming the floor line moves with the pet, so "level" is looser.
        let same_level = b.grounded() && (b.y - self.y).abs() < if self.roam { 30.0 } else { 6.0 };
        let low_near = b.y > self.y - self.body_h * 0.5 && b.y <= self.y + 2.0 && dx.abs() < self.half_w + r;
        if same_level || low_near {
            if dx.abs() < self.half_w * 0.75 + r {
                if dx.abs() > 1.0 {
                    self.facing = dx.signum();
                }
                // A dog grabs it in its mouth and brings it to the user.
                if self.fetches() && matches!(b.kind, BallKind::Ball | BallKind::Bone) && same_level {
                    self.fetch = 1;
                    self.fetch_t = 0.0;
                    self.sfx(Sfx::Play);
                    return;
                }
                // A cat sits down and bats the yarn with a paw, so it rolls a little.
                if !self.human && self.species == Species::Cat && b.kind == BallKind::Yarn && same_level && rng.chance(0.75) {
                    if self.mode == Mode::Act && !self.act_over() {
                        return;
                    }
                    b.vx = self.facing * rng.range(60.0, 220.0);
                    b.vy = -rng.range(0.0, 60.0);
                    b.ground = None;
                    self.sfx(Sfx::Play);
                    self.play(BAT, false, 0.0);
                    return;
                }
                // Animals sometimes flop down and wrestle with the toy instead of kicking it.
                if !self.human && same_level && self.tussle_cd <= 0.0 && rng.chance(0.4) {
                    self.tussle = rng.range(2.5, 4.0);
                    self.tussle_cd = rng.range(6.0, 12.0);
                    self.play(TUSSLE, true, self.tussle + 0.2);
                    return;
                }
                // Kick the ball
                let (vx, vy) = match b.kind {
                    BallKind::Ball => (rng.range(250.0, 700.0), rng.range(150.0, 600.0)),
                    BallKind::Yarn | BallKind::Bone | BallKind::Carrot => (rng.range(200.0, 450.0), rng.range(50.0, 250.0)),
                    BallKind::Mouse | BallKind::Crumb => (rng.range(250.0, 500.0), rng.range(0.0, 100.0)),
                    BallKind::Cricket => (rng.range(150.0, 350.0), rng.range(200.0, 400.0)),
                };
                // Close to the screen edge it gets kicked back the other way.
                let v = world.virt;
                let ahead = b.x + self.facing * 160.0;
                let dir = if ahead < v.left as f32 || ahead > v.right as f32 { -self.facing } else { self.facing };
                b.vx = dir * vx;
                b.vy = -vy;
                self.sfx(Sfx::Play);
                b.ground = None;
                self.set_mode(Mode::Kick, 0.3);
                return;
            }
            // A ball against the screen edge lies beyond where the pet can stand: run as far as
            // it can and paw it back toward the middle.
            let v = world.virt;
            let reach = b.x.clamp(v.left as f32 + self.half_w + 2.0, v.right as f32 - self.half_w - 2.0);
            if (reach - b.x).abs() > 1.0 && (reach - self.x).abs() < 6.0 {
                let mid = (v.left + v.right) as f32 / 2.0;
                b.vx = (mid - b.x).signum() * rng.range(220.0, 420.0);
                b.vy = -rng.range(120.0, 300.0);
                b.ground = None;
                self.facing = (b.x - self.x).signum();
                self.sfx(Sfx::Play);
                self.set_mode(Mode::Kick, 0.35);
                return;
            }
            let sp = self.run_speed() * 0.75;
            self.go_toward(reach, sp, dt, world, rng, 0.0, Mode::Chase);
            return;
        }
        if !b.grounded() {
            if dx.abs() > 1.0 {
                self.facing = dx.signum();
            }
            // Keep running while it bounces close by; only stop to watch a high throw.
            if !(self.mode == Mode::Chase && b.y > self.y - self.body_h * 2.0) {
                self.ensure(Mode::Watch);
            }
            return;
        }
        let bg: Surface = b.ground.unwrap();
        let (bx, by) = (b.x, b.y);
        if self.roam {
            if self.act_over() {
                self.roam_to(bx - dx.signum() * (self.half_w + r), by);
            }
            return;
        }
        if bg.hwnd == 0 && self.ground.is_some_and(|g| g.hwnd == 0 && !g.perch) {
            // On the floor of another screen: walk over, stepping or hopping across the seam.
            let sp = self.run_speed() * 0.75;
            self.go_toward(bx - dx.signum() * (self.half_w + r), sp, dt, world, rng, 0.0, Mode::Chase);
            return;
        }
        if by < self.y {
            // Ball on a higher surface: jump up
            if ((self.y - by < 380.0 && dx.abs() < 450.0) || bg.hwnd == world::PIN) && self.act_cd <= 0.0 {
                let tx = (bx - dx.signum() * (self.half_w + r)).clamp(bg.left as f32 + 5.0, bg.right as f32 - 5.0);
                self.caught = false;
                let act = self.activity;
                self.jump_to(tx, by);
                self.activity = act;
                self.act_cd = 0.8;
            } else {
                self.facing = dx.signum();
                self.ensure(Mode::Watch);
            }
        } else {
            // Ball below: walk off the edge and drop down
            let sp = self.run_speed() * 0.75;
            self.go_toward(bx, sp, dt, world, rng, 1.0, Mode::Chase);
        }
    }

    fn do_toy(&mut self, dt: f32, world: &World, props: &mut Props, rng: &mut Rng) {
        let Some(t) = props.toy.as_mut() else {
            self.activity = Activity::None;
            return;
        };
        if self.act_t > 90.0 {
            props.drop_toy();
            self.activity = Activity::None;
            self.set_mode(Mode::Happy, 1.2);
            return;
        }
        let (tx, ty) = (t.x, t.y);
        let dx = tx - self.x;
        if self.act_cd > 0.0 {
            if dx.abs() > 1.0 {
                self.facing = dx.signum();
            }
            self.ensure(Mode::Watch);
            return;
        }
        if ty > self.y + 30.0 {
            let sp = self.run_speed();
            self.go_toward(tx, sp, dt, world, rng, 1.0, Mode::Chase);
            return;
        }
        if dx.abs() > self.half_w * 0.8 {
            let sp = self.run_speed();
            if !self.go_toward(tx, sp, dt, world, rng, 0.0, Mode::Chase) {
                self.ensure(Mode::Watch);
            }
            return;
        }
        let up = self.y - ty;
        if up < self.body_h * 0.6 {
            // Within reach: swat
            if dx.abs() > 1.0 {
                self.facing = dx.signum();
            }
            t.vx += self.facing * 380.0;
            t.vy -= 120.0;
            self.set_mode(Mode::Kick, 0.3);
            self.hearts(1, rng);
            self.act_cd = 0.5;
        } else if up < 400.0 {
            self.set_mode(Mode::Crouch, 0.3);
            self.pounce = (tx, ty + self.body_h * 0.5);
        } else {
            self.ensure(Mode::Watch);
        }
    }

    /// Follows the window it stands on. Returns false if it falls.
    fn ride(&mut self, dt: f32) -> bool {
        let Some(mut g) = self.ground else {
            self.fall(0.0, 0.0);
            return false;
        };
        if matches!(g.hwnd, 0 | world::PIN) {
            return true;
        }
        match world::window_edge(g.hwnd) {
            None => {
                // Window closed / minimized
                self.want_refresh = true;
                self.fall_keep(0.0, 0.0);
                false
            }
            Some((l, _r, t)) => {
                let (dx, dy) = (l - g.win_left, t - g.win_top);
                if dx == 0 && dy == 0 {
                    return true;
                }
                let knock = (self.body_h * 0.6).max(30.0) as i32;
                if dx.abs() > knock || dy.abs() > knock {
                    // Window dragged/shaken hard: thrown off
                    let k = 0.6 / dt.max(0.001);
                    self.want_refresh = true;
                    self.fall_keep(dx as f32 * k, (dy as f32 * k).min(0.0));
                    self.scared = true;
                    return false;
                }
                self.x += dx as f32;
                self.y += dy as f32;
                g.left += dx;
                g.right += dx;
                g.y += dy;
                g.win_left = l;
                g.win_top = t;
                self.ground = Some(g);
                if self.x < g.left as f32 || self.x > g.right as f32 {
                    self.fall_keep(0.0, 0.0);
                    return false;
                }
                true
            }
        }
    }

    /// Falls but keeps the current activity (resumed after landing).
    fn fall_keep(&mut self, vx: f32, vy: f32) {
        let act = self.activity;
        let hidden = self.mode == Mode::Hidden;
        self.fall(vx, vy);
        // Was inside the WC and its ground vanished: give up the WC trip.
        self.activity = if hidden { Activity::None } else { act };
    }

    /// Rechecks the ground after the window list is rescanned.
    pub fn revalidate(&mut self, world: &World) {
        let Some(g) = self.ground else { return };
        if g.perch {
            // Perches follow their window in ride(); nothing to match against.
            return;
        }
        match world.surface_at(self.x, g.y, g.hwnd) {
            Some(s) => {
                self.ground = Some(Ground { left: s.left, right: s.right, y: s.y, ..g });
            }
            None if self.mode != Mode::Drag => self.fall_keep(0.0, 0.0),
            None => {}
        }
    }

    fn land_on(&mut self, s: Surface) -> bool {
        let (win_left, win_top) = if matches!(s.hwnd, 0 | world::PIN) {
            (0, 0)
        } else {
            match world::window_edge(s.hwnd) {
                Some((l, _, t)) => (l, t),
                None => return false,
            }
        };
        self.ground =
            Some(Ground { hwnd: s.hwnd, left: s.left, right: s.right, y: s.y, win_left, win_top, perch: false });
        self.y = s.y as f32;
        true
    }

    /// Free-roam: the ground is an imaginary floor line at the pet's own height.
    fn roam_ground(&mut self) {
        let [l, t, r, b] = self.roam_area;
        // Never off the work area: the whole figure stays visible.
        self.x = self.x.clamp(l + self.half_w, (r - self.half_w).max(l + self.half_w));
        self.y = self.y.clamp(t + self.body_h, b.max(t + self.body_h));
        self.ground = Some(Ground { hwnd: 0, left: l as i32, right: r as i32, y: self.y.round() as i32, win_left: 0, win_top: 0, perch: true });
    }

    /// Free-roam: sets off along a gentle curve to (tx, ty), clamped to the work area.
    fn start_path(&mut self, tx: f32, ty: f32) {
        let [l, t, r, b] = self.roam_area;
        let tx = tx.clamp(l + self.half_w, r - self.half_w);
        let ty = ty.clamp(t + self.body_h, b);
        let (dx, dy) = (tx - self.x, ty - self.y);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 4.0 {
            self.path = None;
            return;
        }
        // Bend the path sideways by up to a third of its length.
        let bend = (self.anim * 12.9 + self.x * 0.013).sin() * 0.33;
        let c = (self.x + dx * 0.5 - dy * bend, self.y + dy * 0.5 + dx * bend);
        let c = (c.0.clamp(l + self.half_w, r - self.half_w), c.1.clamp(t + self.body_h, b));
        self.path = Some(RoamPath { a: (self.x, self.y), c, b: (tx, ty), t: 0.0, len: dist * 1.1 });
        if !matches!(self.mode, Mode::Walk | Mode::Chase) {
            self.set_mode(Mode::Walk, 60.0);
        }
    }

    /// Free-roam: heads for (tx, ty). Once a path ends short of it (the spot lies at the
    /// screen edge, or is only a few pixels off) the pet simply steps onto it, so walking to
    /// a bowl, basin or toy always arrives instead of running on the spot forever.
    fn roam_to(&mut self, tx: f32, ty: f32) {
        if self.path.is_some() {
            return;
        }
        let (dx, dy) = (tx - self.x, ty - self.y);
        if dx * dx + dy * dy > 40.0 * 40.0 {
            self.start_path(tx, ty);
            if let Some(p) = self.path {
                // The path ends where the work area allows; that counts as arriving too.
                let (ex, ey) = p.b;
                if (ex - tx).abs() > 1.0 || (ey - ty).abs() > 1.0 {
                    self.path = Some(RoamPath { b: (ex, ey), ..p });
                }
                return;
            }
        }
        self.x = tx;
        self.y = ty;
        self.roam_ground();
        self.roam_yaw = None;
    }

    /// Its limb reaches up for the mouse pointer.
    pub fn reaching(&self) -> bool {
        self.follow_cursor
    }

    fn follow_path(&mut self, dt: f32) {
        let Some(mut p) = self.path else { return };
        // Moved by something else (dragged, summoned): forget the old route instead of
        // snapping back onto it.
        let (ex, ey) = p.at(p.t);
        if (ex - self.x).abs() + (ey - self.y).abs() > 20.0 {
            self.path = None;
            self.roam_yaw = None;
            return;
        }
        let fast = self.mode == Mode::Chase || self.pace > 1.6 || self.activity != Activity::None;
        let speed = if fast { self.run_speed() * 0.8 } else { self.walk_speed() * self.pace.max(0.8) };
        p.t = (p.t + speed * dt / p.len.max(1.0)).min(1.0);
        let (x, y) = p.at(p.t);
        let (dx, dy) = (x - self.x, y - self.y);
        self.face_move(dx, dy);
        if dx.abs() + dy.abs() > 0.5 {
            self.roam_yaw = Some(dy.atan2(dx));
        }
        self.x = x;
        self.y = y;
        self.roam_ground();
        self.ensure(if fast { Mode::Chase } else { Mode::Walk });
        if p.t >= 1.0 {
            self.path = None;
            self.roam_yaw = None;
            if self.corner_hunt {
                self.set_mode(Mode::Corner, 40.0);
            } else if self.activity == Activity::None {
                self.set_mode(Mode::Idle, 0.8);
            }
        } else {
            self.path = Some(p);
        }
    }

    fn update_air(&mut self, dt: f32, world: &World, inp: &Input, props: &mut Props, rng: &mut Rng) {
        if self.roam {
            // No gravity in free-roam: it stays where it was let go or thrown.
            self.vx = 0.0;
            self.vy = 0.0;
            self.path = None;
            self.roam_yaw = None;
            self.roam_ground();
            self.set_mode(Mode::Sit, 1.0);
            return;
        }
        self.vy = (self.vy + GRAVITY * dt).min(MAX_FALL);
        let prev_y = self.y;
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        let v = world.virt;
        if self.x - self.half_w < v.left as f32 {
            self.x = v.left as f32 + self.half_w;
            self.vx = self.vx.abs() * 0.5;
        } else if self.x + self.half_w > v.right as f32 {
            self.x = v.right as f32 - self.half_w;
            self.vx = -self.vx.abs() * 0.5;
        }
        if self.y - self.body_h < v.top as f32 {
            self.y = v.top as f32 + self.body_h;
            self.vy = self.vy.abs() * 0.3;
        }

        // Caught the yarn ball
        if self.activity == Activity::Toy && !self.caught {
            if let Some(t) = &mut props.toy {
                let (hx, hy) = (self.x, self.y - self.body_h * 0.6);
                let (dx, dy) = (hx - t.x, hy - (t.y - props.s * 3.0));
                let reach = self.body_h * 0.7;
                if dx * dx + dy * dy < reach * reach {
                    self.caught = true;
                    t.vy -= 350.0;
                    t.vx += self.vx * 0.4;
                    self.happy_landing = true;
                    self.hearts(2, rng);
                }
            }
        }

        if self.vy >= 0.0 {
            if let Some(s) = world.find_landing(self.x, prev_y, self.y) {
                let impact = self.vy;
                if self.land_on(s) {
                    self.vx = 0.0;
                    self.vy = 0.0;
                    if self.knock != 0.0 {
                        // Knocked over: tumbles on along the ground the way it was sent.
                        self.facing = std::mem::take(&mut self.knock).signum();
                        self.set_mode(Mode::Roll, 0.9);
                        self.dazed = true;
                        return;
                    }
                    if impact > 1500.0 || self.scared {
                        if self.human && impact > 1500.0 {
                            self.sfx(Sfx::Ouch);
                        }
                        self.scared = false;
                        self.alert();
                        self.chase_cd = 4.0;
                    } else if self.cheer_hops > 1 {
                        self.cheer_hops -= 1;
                        self.hearts(1, rng);
                        self.sparkles(rng);
                        self.sfx(Sfx::Boing);
                        self.fall_keep(0.0, -430.0);
                        self.happy_landing = true;
                        return;
                    } else if self.happy_landing {
                        self.cheer_hops = 0;
                        self.set_mode(Mode::Happy, 1.5);
                    } else if self.corner_hunt {
                        self.set_mode(Mode::Corner, 40.0);
                    } else {
                        self.set_mode(Mode::Idle, 0.8);
                    }
                    self.happy_landing = false;
                    return;
                }
            }
        }

        if self.y > v.bottom as f32 + 400.0 {
            self.summon(inp.cursor.0, v.top as f32);
        }
    }

    /// One walking step. Returns false if it had to stop, turn around or fall.
    /// drop = chance to step off a window edge (and fall) instead of turning around.
    fn walk_step(&mut self, speed: f32, dt: f32, world: &World, rng: &mut Rng, drop: f32) -> bool {
        let Some(g) = self.ground else { return false };
        let nx = self.x + self.facing * speed * dt;
        let v = world.virt;
        if nx - self.half_w < v.left as f32 || nx + self.half_w > v.right as f32 {
            self.facing = -self.facing;
            return false;
        }
        if nx < g.left as f32 || nx > g.right as f32 {
            // Neighbouring monitor at the same height
            if let Some(s) = world.surface_at(nx, g.y, g.hwnd) {
                self.ground = Some(Ground { left: s.left, right: s.right, ..g });
                self.x = nx;
                return true;
            }
            // Neighbouring monitor whose bottom edge sits a little higher or lower (a taskbar on
            // only one of them): step over the seam and keep going, whatever the pet was doing.
            if g.hwnd == 0 && !g.perch {
                if let Some(s) = world.floor_at(nx).filter(|s| s.y != g.y) {
                    if ((s.y - g.y) as f32).abs() <= self.body_h * 0.8 {
                        self.x = nx;
                        self.ground = Some(Ground { left: s.left, right: s.right, y: s.y, ..g });
                        self.y = s.y as f32;
                        return true;
                    }
                    // Too far to step: jump over onto it.
                    self.jump_to(nx + self.facing * self.half_w * 2.0, s.y as f32);
                    return false;
                }
            }
            if (g.hwnd != 0 || g.perch) && drop > 0.0 && rng.chance(drop) {
                // From a window's top corner, sometimes climb down its side instead of jumping.
                let edge = if self.facing > 0.0 { g.right } else { g.left };
                let wall = world
                    .walls
                    .iter()
                    .find(|w| w.hwnd == g.hwnd && (w.x - edge).abs() <= 3 && w.side as f32 == self.facing)
                    .copied();
                if let (Some(w), false, true) = (wall, g.perch, rng.chance(0.5)) {
                    self.start_climb(w, 1.0, g.y as f32 + self.climb_h);
                    return false;
                }
                self.x = nx;
                self.fall_keep(self.facing * speed, -80.0);
                return false;
            }
            self.facing = -self.facing;
            return false;
        }
        self.x = nx;
        true
    }

    /// People sit down only after standing for a while; animals sit whenever they like.
    fn wants_seat(&self) -> bool {
        !self.human || self.stand_t >= self.stand_need
    }

    fn decide(&mut self, world: &World, props: &mut Props, mis: &mut Mischief, rng: &mut Rng) {
        // Needs first
        if self.pending_poop {
            self.pending_poop = false;
            if self.human {
                self.begin_activity(Activity::Wc, props, mis);
            } else {
                self.set_mode(Mode::Poop, 1.5);
            }
            return;
        }
        if self.needs.begging() && self.beg_cd <= 0.0 {
            self.set_mode(Mode::Beg, rng.range(10.0, 16.0));
            return;
        }
        // Hungry: hardly any energy for play, mostly sits or lies about.
        if self.needs.hungry() && !self.manual && self.activity == Activity::None && rng.chance(0.7) {
            let (m, t) = if self.human && !self.wants_seat() {
                (Mode::Idle, rng.range(4.0, 8.0))
            } else if self.human || rng.chance(0.6) {
                (Mode::Sit, rng.range(5.0, 10.0))
            } else {
                (Mode::Loaf, rng.range(6.0, 12.0))
            };
            self.set_mode(m, t);
            return;
        }
        if self.manual {
            let r = rng.f32();
            let (m, t) = if r < 0.55 || !self.wants_seat() {
                (Mode::Idle, rng.range(2.0, 5.0))
            } else if r < 0.85 || self.human {
                (Mode::Sit, rng.range(3.0, 8.0))
            } else {
                (Mode::Loaf, rng.range(4.0, 10.0))
            };
            self.set_mode(m, t);
            return;
        }
        // A person who feels grubby goes for a bath without being asked.
        if self.human && self.needs.dirt_level() >= 2 {
            self.say(Topic::BathTime);
            self.begin_activity(Activity::Bath, props, mis);
            return;
        }
        // Too dirty: uncomfortable, scratches and shakes.
        if self.needs.dirt_level() >= 2 && rng.chance(0.25) {
            self.spawn(Glyph::Stink, -1.0, -4.0, 0.0, -5.0, 1.8);
            self.play(UNCOMFY, false, 0.0);
            return;
        }
        // Woken at night: stands about yawning and shuffles a few steps, then back to bed.
        if self.groggy > 0.0 {
            self.spawn(Glyph::Zed, 1.0, -8.0, 4.0, -5.0, 2.0);
            let r = rng.f32();
            if r < 0.5 {
                self.play(if self.human { DROWSY_HUMAN } else { DROWSY_ANIMAL }, false, 0.0);
            } else if r < 0.75 || self.ground.is_some_and(|g| g.perch) {
                self.set_mode(Mode::Sit, rng.range(2.0, 4.0));
            } else {
                self.set_mode(Mode::Walk, rng.range(1.0, 2.0));
            }
            return;
        }
        // A pet placed by the user stays put for a while, then hops down on its own.
        if self.ground.is_some_and(|g| g.perch) && !self.roam {
            if self.bedtime {
                self.set_mode(Mode::Sleep, 20.0);
                return;
            }
            if self.perch_t <= 0.0 {
                let dir = rng.sign();
                self.fall_keep(dir * 140.0, -220.0);
                return;
            }
            let r = rng.f32();
            let (m, t) = if r < 0.3 {
                (Mode::Sit, rng.range(3.0, 8.0))
            } else if r < 0.5 {
                (Mode::Groom, rng.range(2.0, 4.0))
            } else if r < 0.7 {
                (Mode::Loaf, rng.range(4.0, 10.0))
            } else if r < 0.85 {
                (Mode::Lie, rng.range(5.0, 12.0))
            } else {
                (Mode::Sleep, rng.range(8.0, 20.0))
            };
            self.set_mode(m, t);
            return;
        }

        // The user's chosen bedtime: off to bed.
        if self.bedtime {
            self.begin_activity(Activity::Sleep, props, mis);
            return;
        }
        // Needs a wee: animals go on the spot, people use the toilet.
        if self.pee_t <= 0.0 && self.ground.is_some() {
            self.pee_t = rng.range(1500.0, 3000.0);
            if self.human {
                self.begin_activity(Activity::Wc, props, mis);
            } else {
                self.peed = false;
                self.set_mode(Mode::Pee, 2.4);
            }
            return;
        }
        // A poop thrown at the screen when cross, at most every few minutes. Giant hand tricks
        // are never picked by the pet itself: the user starts them, in a room.
        if self.stunt_cd <= 0.0 && self.ground.is_some() {
            let pick = if self.needs.angry() && rng.chance(0.08) { Some(Stunt::Throw) } else { None };
            if let Some(st) = pick {
                self.stunt = Some(st);
                self.stunt_user = false;
                self.stunt_cd = rng.range(300.0, 600.0);
                return;
            }
        }
        // In high spirits: rolls about on the floor now and then.
        if self.needs.mood > 70.0 && rng.chance(0.06) {
            self.facing = rng.sign();
            self.set_mode(Mode::Roll, rng.range(1.0, 1.8));
            return;
        }
        // Cross, or left alone for long: off to a corner to sulk or mope for a while.
        if self.corner_cd <= 0.0 && self.ground.is_some() && !self.manual {
            let angry = self.needs.angry() && rng.chance(0.25);
            if angry || (self.lonely_stage() >= 3 && rng.chance(0.3)) {
                self.corner_cd = rng.range(240.0, 480.0);
                self.corner_sad = !angry;
                self.corner_chill = false;
                self.set_mode(Mode::Corner, rng.range(25.0, 40.0));
                return;
            }
        }
        // Left alone for long: waiting, bored, lonely, crying (never non-stop).
        let stage = self.lonely_stage();
        if stage >= 1 && rng.chance([0.0, 0.4, 0.55, 0.7, 0.85][stage as usize]) {
            match stage {
                1 => {
                    if rng.chance(0.3) {
                        self.say(Topic::Waiting);
                    }
                    self.start_play(PlayKind::WatchCursor, props, mis);
                }
                2 => {
                    self.spawn(Glyph::Dots, -2.0, -8.0, 0.0, -1.0, 2.0);
                    if rng.chance(0.4) {
                        self.say(Topic::Bored);
                    }
                    self.play(if self.human { BORED_HUMAN } else { BORED }, false, 0.0);
                    self.feel_anim = FeelAnim::Sad;
                }
                4 if self.cry_cd <= 0.0 && self.human => {
                    self.cry_cd = rng.range(1500.0, 2400.0);
                    self.say(Topic::Crying);
                    self.play(CRY, true, rng.range(12.0, 20.0));
                    self.feel_anim = FeelAnim::Cry;
                }
                _ => {
                    if rng.chance(0.5) {
                        self.say(Topic::Lonely);
                    }
                    self.play(if self.human { LONELY_HUMAN } else { LONELY }, false, 0.0);
                    self.feel_anim = FeelAnim::Sad;
                }
            }
            return;
        }

        use Behavior as B;
        let lonely = if self.user_idle > LONELY_AFTER { 1.0 } else { 0.0 };
        let fond = self.brain.fondness();
        let mut o: Vec<(B, f32)> = vec![
            (B::Idle, 1.0),
            (B::Wander, 1.4),
            (B::Sit, if !self.human { 0.5 } else if self.wants_seat() { 1.5 } else { 0.0 }),
            (B::Lie, if !self.human { 0.6 } else if self.wants_seat() { 0.3 } else { 0.05 }),
            (B::Nap, 0.3 + lonely * 0.4),
            (B::Stretch, 0.35),
            (B::Jump, 0.6),
            (B::Climb, 0.4),
            (B::WatchCursor, 0.3),
            (B::Approach, (0.15 + lonely * 0.3) * fond),
            (B::Greet, 0.2 * fond),
            (B::Stare, 0.1),
            (B::Gift, (0.05 + lonely * 0.05) * fond),
            (B::Fart, 0.04),
            (B::Avoid, ((COLD - self.brain.affection) / COLD).max(0.0) * 1.2),
        ];
        if self.human {
            let broke = if self.needs.coins < FOOD_PRICE * 2 { 0.6 } else { 0.0 };
            let beauty = if self.female { 0.3 } else { 0.08 };
            o.extend([
                (B::Exercise, if self.female { 0.18 } else { 0.3 }),
                (B::Work, 0.2 + broke),
                (B::Gaming, if self.female { 0.18 } else { 0.28 }),
                (B::BedSleep, 0.06),
                (B::ChaseBall, if self.female { 0.08 } else { 0.16 }),
                (B::Beauty, beauty),
            ]);
        } else {
            o.extend([
                (B::Groom, 0.6),
                (B::Loaf, 0.7),
                (B::Yarn, 0.3 + lonely * 0.3),
                (B::ChaseBall, 0.25),
                (B::ToyMouse, 0.25),
                (B::LieOnCursor, 0.15),
                (B::BedSleep, 0.1),
            ]);
            if self.steal_enabled && self.cursor_cd <= 0.0 {
                o.push((B::CarryCursor, 0.15));
            }
        }
        if self.chase_enabled && self.cursor_cd <= 0.0 && self.chase_cd <= 0.0 {
            o.push((B::ChaseCursor, 0.15));
        }
        if self.mischief_enabled && self.mischief_cd <= 0.0 && self.user_idle > MISCHIEF_AFTER {
            o.push((B::Mischief, 1.3));
        }
        // How busy the pet keeps itself (settings): scales everything but resting.
        let busy = [0.5, 1.0, 1.7][self.autonomy.min(2) as usize];
        for (b, w) in &mut o {
            if !matches!(b, B::Idle | B::Sit | B::Lie | B::Loaf | B::Nap | B::Groom) {
                *w *= busy;
            }
        }
        match self.brain.choose(&o, rng) {
            B::Idle => {
                let calm = [1.8, 1.0, 0.6][self.autonomy.min(2) as usize];
                self.set_mode(Mode::Idle, rng.range(1.5, 4.0) * calm);
                self.chatter(rng);
            }
            // Its own play tower is the best thing to climb.
            B::Jump | B::Climb if !self.human && !self.companion && !self.gym.is_empty() && rng.chance(0.7) => self.start_play(PlayKind::Gym, props, mis),
            B::Wander | B::Jump | B::Climb if self.roam => {
                // Free-roam: a curved walk to anywhere on the screen, sometimes over to the cursor.
                let [l, t, r, b2] = self.roam_area;
                let (tx, ty) = if rng.chance(0.3) {
                    (self.last_cursor.0, self.last_cursor.1 + self.body_h * 0.5)
                } else {
                    (rng.range(l + self.half_w, r - self.half_w), rng.range(t + self.body_h * 1.5, b2))
                };
                self.pace = if rng.chance(0.2) { 2.0 } else { rng.range(0.9, 1.3) };
                self.start_path(tx, ty);
            }
            B::Wander => {
                self.facing = rng.sign();
                if self.brain.jumpy() {
                    // Shy pets head for the nearer end of their ledge.
                    if let Some(g) = self.ground {
                        self.facing = if self.x - g.left as f32 > g.right as f32 - self.x { 1.0 } else { -1.0 };
                    }
                }
                let r = rng.f32();
                let (pace, t) = if r < 0.15 {
                    (rng.range(2.2, 3.0), rng.range(0.8, 1.6))
                } else if r < 0.4 {
                    (rng.range(0.6, 0.85), rng.range(3.0, 7.0))
                } else {
                    (rng.range(0.9, 1.3), rng.range(2.0, 6.0))
                };
                self.set_mode(Mode::Walk, t);
                self.pace = pace;
                self.crawl = pace < 0.9 && rng.chance(0.4);
            }
            B::Sit => {
                // People only sit when their legs are tired, so they rest a bit longer.
                let t = if self.human { rng.range(6.0, 12.0) } else { rng.range(2.5, 6.0) };
                self.set_mode(Mode::Sit, t);
                // Long sits are often relaxed ones.
                if rng.chance(0.25) {
                    self.sit_style = SIT_STYLES[1 + (rng.f32() * (SIT_STYLES.len() - 1) as f32) as usize % (SIT_STYLES.len() - 1)];
                    self.timer += 3.0;
                }
                self.chatter(rng);
            }
            B::Lie if rng.chance(0.3) => self.play(SPRAWL, true, rng.range(5.0, 12.0)),
            B::Lie => self.set_mode(Mode::Lie, rng.range(5.0, 12.0)),
            B::Groom => self.set_mode(Mode::Groom, rng.range(2.0, 4.0)),
            B::Loaf => self.set_mode(Mode::Loaf, rng.range(4.0, 10.0)),
            B::Nap => self.set_mode(Mode::Sleep, rng.range(20.0, 60.0)),
            B::Fart => {
                self.sfx(Sfx::Fart);
                self.spawn(Glyph::Stink, -self.facing * 6.0, -2.0, -self.facing * 2.0, -3.0, 1.6);
                if self.human {
                    self.say(Topic::Fart);
                }
                self.play(FART, false, 0.0);
            }
            B::Stretch => {
                self.sfx(Sfx::Yawn);
                self.play(if rng.chance(0.5) { STRETCH } else { YAWN }, false, 0.0);
            }
            B::Jump => match self.pick_jump(world, rng) {
                Some((tx, ty)) => self.jump_to(tx, ty),
                None => self.set_mode(Mode::Idle, rng.range(1.0, 2.5)),
            },
            B::Climb => {
                let first = rng.sign();
                for dir in [first, -first] {
                    if let Some(w) = world.wall_ahead(self.x, self.y, dir, 450.0) {
                        if self.ground.is_some_and(|g| (w.bottom - g.y).abs() <= 4) {
                            self.climb_goal = Some(w);
                            self.set_mode(Mode::Walk, 12.0);
                            return;
                        }
                    }
                }
                self.set_mode(Mode::Idle, rng.range(1.0, 2.0));
            }
            B::Mischief | B::Gift | B::CarryCursor | B::LieOnCursor if self.companion => self.set_mode(Mode::Idle, rng.range(1.5, 3.0)),
            B::BedSleep if self.companion => self.set_mode(Mode::Sleep, rng.range(20.0, 50.0)),
            B::Mischief if !self.human && rng.chance(0.35) => {
                // Digs a hole in the screen, then trots off leaving muddy paw prints.
                self.mischief_cd = rng.range(15.0, 40.0);
                for i in 0..4 {
                    self.spawn(Glyph::Puff, self.facing * (4.0 + i as f32), -1.0, self.facing * 2.0, -3.0, 0.8);
                }
                self.sfx(Sfx::Dig);
                self.play(DIG, false, 0.0);
                self.after_act = AfterAct::Hole;
            }
            B::Mischief => {
                self.mischief_cd = rng.range(15.0, 40.0);
                self.want_scan = true;
                self.set_mode(if self.wants_seat() { Mode::Sit } else { Mode::Idle }, 1.0);
            }
            // Pets never get toys out themselves: they play with one the user left lying about.
            B::Yarn | B::ChaseBall | B::ToyMouse if props.ball.as_ref().is_some_and(|b| !b.held) => self.play_with_ball(props, mis),
            // No toy out: it strolls about instead of sitting and waiting.
            B::Yarn | B::ChaseBall | B::ToyMouse => {
                self.facing = rng.sign();
                self.set_mode(Mode::Walk, rng.range(2.0, 4.0));
            }
            B::CarryCursor => self.start_play(PlayKind::CarryCursor, props, mis),
            B::LieOnCursor => self.start_play(PlayKind::LieOnCursor, props, mis),
            B::WatchCursor => self.start_play(PlayKind::WatchCursor, props, mis),
            B::Approach => self.start_play(PlayKind::Approach, props, mis),
            B::Avoid => {
                // Turns its back on the cursor and walks off, sulking.
                self.facing = if self.last_cursor.0 > self.x { -1.0 } else { 1.0 };
                self.spawn(Glyph::Dots, -2.0, -8.0, 0.0, -2.0, 1.2);
                if self.human && rng.chance(0.4) {
                    self.say(Topic::Cold);
                } else if rng.chance(0.3) {
                    self.sfx(Sfx::Sad);
                }
                self.set_mode(Mode::Walk, rng.range(1.5, 3.0));
                self.pace = 1.2;
            }
            B::Gift => self.start_play(PlayKind::Gift, props, mis),
            B::ChaseCursor => {
                self.chase_cd = 3.0;
                self.alert();
            }
            B::Greet => {
                if rng.chance(0.5) {
                    self.say(Topic::Greet);
                }
                self.voice();
                self.hearts(1, rng);
                self.interact_t = 2.0;
                self.play(GREET, false, 0.0);
            }
            B::Stare => {
                self.spawn(Glyph::Dots, -2.0, -8.0, 0.0, -1.0, 2.5);
                self.play(STARE, false, 0.0);
            }
            B::Exercise => {
                let ex = Exercise::ALL[(rng.next_u64() % Exercise::ALL.len() as u64) as usize];
                self.start_exercise(ex, props, mis);
            }
            B::Work => self.begin_activity(Activity::Work, props, mis),
            B::Gaming => self.begin_activity(Activity::Gaming, props, mis),
            B::BedSleep => self.begin_activity(Activity::Sleep, props, mis),
            B::Beauty => self.start_beauty(props, mis),
        }
    }

    /// Seconds the pet watches a movie at a time, leaving time for eating and sleeping.
    pub const MOVIE_TIME: f32 = 180.0;

    /// Goes to the floor under the movie theater and sits watching until it closes.
    pub(super) fn do_movie(&mut self, dt: f32, world: &World, rng: &mut Rng) {
        let floor = self.movie.and_then(|mx| world.surfaces.iter().filter(|s| s.hwnd == 0 && mx >= s.left as f32 && mx <= s.right as f32).max_by_key(|s| s.y).map(|f| (mx, *f)));
        let Some((mx, f)) = floor.filter(|_| self.act_t < Self::MOVIE_TIME) else {
            self.activity = Activity::None;
            self.set_mode(Mode::Happy, 1.0);
            return;
        };
        let tx = mx.clamp(f.left as f32 + self.half_w, (f.right as f32 - self.half_w).max(f.left as f32 + self.half_w));
        if self.phase == PH_MAIN && (tx - self.x).abs() > self.half_w * 2.0 {
            // The theater was moved: over to it again.
            self.phase = PH_GO;
        }
        if self.phase == PH_GO {
            if self.travel(tx, f.y as f32, Some(0), dt, world, rng) {
                self.phase = PH_MAIN;
            }
            return;
        }
        self.ensure(Mode::Sit);
    }

    pub fn start_play(&mut self, kind: PlayKind, props: &mut Props, mis: &mut Mischief) {
        self.begin_activity(Activity::Play, props, mis);
        self.play_kind = kind;
    }

    /// Picks a higher window edge within jumping range.
    fn pick_jump(&self, world: &World, rng: &mut Rng) -> Option<(f32, f32)> {
        let cands: Vec<(f32, f32)> = world
            .surfaces
            .iter()
            .filter(|s| {
                let up = self.y - s.y as f32;
                up > 20.0 && up < 380.0 && s.right - s.left > 50
            })
            .filter_map(|s| {
                let tx = self.x.clamp(s.left as f32 + 20.0, s.right as f32 - 20.0);
                ((tx - self.x).abs() < 450.0).then_some((tx, s.y as f32))
            })
            .collect();
        if cands.is_empty() {
            None
        } else {
            Some(cands[(rng.next_u64() % cands.len() as u64) as usize])
        }
    }

    /// Jumps along a parabola to (tx, ty).
    fn jump_to(&mut self, tx: f32, ty: f32) {
        if self.roam {
            self.start_path(tx, ty);
            return;
        }
        let apex = self.y.min(ty) - 45.0;
        let vy0 = -(2.0 * GRAVITY * (self.y - apex)).sqrt();
        let t_up = -vy0 / GRAVITY;
        let t_down = (2.0 * (ty - apex).max(1.0) / GRAVITY).sqrt();
        let vx = (tx - self.x) / (t_up + t_down);
        if vx.abs() > 1.0 {
            self.facing = vx.signum();
        }
        self.fall(vx, vy0);
    }
}
