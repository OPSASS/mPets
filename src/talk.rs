use crate::brain::Personality;
use crate::voxel::Species;
use crate::rng::Rng;
use crate::scene::Exercise;

/// What the pet wants to say; turned into a sentence with the user's chosen forms of address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Intro,
    Morning,
    Noon,
    Afternoon,
    Evening,
    LateNight,
    CheckIn,
    Story,
    Joke,
    InvitePlay,
    Happy,
    Hungry,
    Dirty,
    Sleepy,
    RestEyes,
    Water,
    WorkStart,
    WorkChat,
    WorkDone,
    Yummy,
    Dislike,
    Full,
    BathDone,
    GoodNight,
    GoodMorning,
    GameStart,
    GameWin,
    GameLose,
    ExerciseDone,
    Beauty,
    Selfie,
    Dressed,
    Waiting,
    Bored,
    Fart,
    BathTime,
    /// Dizzy after being shaken.
    Dizzy,
    /// Keeping away from a user it does not like.
    Cold,
    /// Very fond of the user.
    Fond,
    /// Sick after being shaken too long.
    Sick,
    Lonely,
    Crying,
    Reunion,
    Shy,
    Petted,
    Annoyed,
    Gift,
    Greet,
    Search,
    Startled,
    /// Small talk to nobody in particular while idle (hi, hello, blah blah...).
    Chatter,
    /// To the friend: off to the shops.
    Shopping,
    ShoppingDone,
    /// Quarrelling with the friend.
    Argue,
    /// Making up after a quarrel.
    MakeUp,
    /// A stroll with the boyfriend or girlfriend.
    Date,
    /// Taking the animal friend out on its lead.
    WalkDog,
    /// Make-up together with the friend.
    BeautyTogether,
    /// Music: humming along to a soft song, a sad song, swaying, dancing, house with the lights.
    MusicCalm,
    SadSong,
    MusicSway,
    MusicDance,
    MusicHouse,
    /// Worn out from dancing.
    DanceTired,
    /// The music stopped after a good dance.
    MusicOver,
}

/// What the user asked the pet to do in a chat message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Sleep,
    Wake,
    Bath,
    Eat,
    Work,
    Exercise(Option<Exercise>),
    Gaming,
    Beauty,
    Ball,
    Sit,
    Lie,
    Dress,
    Dance,
}

/// Who is talking to whom.
#[derive(Clone, Debug)]
pub struct Persona {
    pub name: String,
    /// What the pet calls the user.
    pub user: String,
    /// What the pet calls itself.
    pub me: String,
    pub personality: Personality,
    /// Animals do not talk: every line is an animal sound.
    pub animal: bool,
    pub species: Species,
}

/// The pet's situation, so answers fit what it is doing and feeling.
#[derive(Clone, Copy, Default)]
pub struct Status {
    pub hungry: bool,
    pub dirty: bool,
    pub tired: bool,
    pub sad: bool,
    pub happy: bool,
    /// Short description of what it is doing ("đang làm việc").
    pub doing: &'static str,
    pub hour: u32,
    pub minute: u32,
    pub day: u32,
    pub month: u32,
    /// 0 = Sunday.
    pub weekday: u32,
}

/// What the pet is waiting to hear about after its last line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ask {
    /// Yes/no questions.
    Tired,
    Play,
    Busy,
    Ate,
    /// "Why?" after the user showed a feeling: the next message is the reason.
    WhySad,
    WhyHappy,
    WhyAngry,
    WhyTired,
    WhyScared,
}

pub struct Reply {
    pub text: String,
    pub act: Option<Act>,
    /// Text to look up in the browser.
    pub search: Option<String>,
    /// The user was nice (compliment, love) or mean.
    pub praised: bool,
    pub insulted: bool,
}

/// Picks lines without repeating itself and keeps the context of the current conversation.
pub struct Talker {
    pub persona: Persona,
    last: Vec<(usize, usize)>,
    ask: Option<Ask>,
    /// The user's own name, if they told it in this session.
    user_name: Option<String>,
    /// Messages exchanged in this conversation.
    pub turns: u32,
}

/// Lowercase without Vietnamese diacritics, punctuation turned into spaces, padded with spaces.
pub fn fold(s: &str) -> String {
    let mut out = String::from(" ");
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        let base = match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if base == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(base);
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// Lowercase with diacritics kept, punctuation turned into spaces, padded with spaces.
/// Used for words that become ambiguous without marks ("ngu" / "ngủ").
pub fn plain(s: &str) -> String {
    let mut out = String::from(" ");
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        let c = if c.is_alphanumeric() { c } else { ' ' };
        if c == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(c);
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// Whole-word / whole-phrase match on a folded text.
fn has(t: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| t.contains(&format!(" {p} ")))
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Feeling shown in a message by emoticons and short sounds (before words are looked at).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mood {
    Sad,
    Happy,
    Angry,
    Love,
}

fn emoticon(input: &str) -> Option<Mood> {
    let s = input.to_lowercase();
    let any = |l: &[&str]| l.iter().any(|x| s.contains(x));
    if any(&[":((", ":(", ":'(", ";(", "t_t", "t.t", "tt_tt", "😢", "😭", "😞", "😔", "☹", "🥺", ":<", "=(("]) {
        Some(Mood::Sad)
    } else if any(&[">:(", "😡", "😠", "🤬", "-_-"]) {
        Some(Mood::Angry)
    } else if any(&["<3", "❤", "😍", "🥰", "😘"]) {
        Some(Mood::Love)
    } else if any(&[":))", ":)", ":d", "=))", "=)", "^^", "^_^", "xd", "😂", "🤣", "😄", "😁", "😆", "😊", ":p"]) {
        Some(Mood::Happy)
    } else {
        None
    }
}

/// One chat pattern: any of `keys` (folded, or with marks when `marks`) gives one of `say`.
struct Rule {
    keys: &'static [&'static str],
    marks: bool,
    say: &'static [&'static str],
    ask: Option<Ask>,
    act: Option<Act>,
    praised: bool,
    insulted: bool,
}

const fn r(keys: &'static [&'static str], say: &'static [&'static str]) -> Rule {
    Rule { keys, marks: false, say, ask: None, act: None, praised: false, insulted: false }
}

const fn act(keys: &'static [&'static str], say: &'static [&'static str], a: Act) -> Rule {
    Rule { keys, marks: false, say, ask: None, act: Some(a), praised: false, insulted: false }
}

/// Requests to the pet; checked first.
const ACTS: &[Rule] = &[
    act(&["di ngu di", "ngu di", "em ngu di", "ban ngu di", "ngu thoi", "di nghi di", "len giuong"], &["Dạ, {me} đi ngủ đây. Chúc {u} ngủ ngon!", "Ừm, {me} cũng buồn ngủ rồi..."], Act::Sleep),
    act(&["day di", "thuc day", "day thoi", "day nao"], &["Dạ dạ, {me} dậy đây!", "Oáp... dậy rồi nè!"], Act::Wake),
    act(&["di tam", "tam di", "tam rua", "tam thoi", "di tam di"], &["Đi tắm thôi!", "Dạ, {me} đi tắm liền!"], Act::Bath),
    act(&["an di", "an com di", "di an di", "cho an", "an thoi", "an nhe", "di an com"], &["Yeah, ăn thôi!", "Đói quá, {me} đi ăn đây!"], Act::Eat),
    act(&["lam viec di", "di lam di", "lam viec", "lam bai di"], &["Dạ, {me} đi làm việc đây!", "Làm việc thôi nào!"], Act::Work),
    act(&["yoga"], &["Tập yoga thôi!"], Act::Exercise(Some(Exercise::Yoga))),
    act(&["chay bo"], &["Chạy bộ nào!"], Act::Exercise(Some(Exercise::Run))),
    act(&["nhay day"], &["Nhảy dây nè!"], Act::Exercise(Some(Exercise::Rope))),
    act(&["nhay di", "nhay mua", "nhay nao", "quay di", "quay len", "nhay theo nhac", "lac lu"], &["Quẩy thôi! Nhìn {me} nè!", "Bật nhạc lên nào!"], Act::Dance),
    act(&["nang ta", "tap ta", "tap gym", "di gym"], &["Lên tạ thôi!"], Act::Exercise(Some(Exercise::Weights))),
    act(&["dap xe"], &["Đạp xe nào!"], Act::Exercise(Some(Exercise::Bike))),
    act(&["tap the duc", "tap the thao", "van dong di", "aerobic", "squat", "gian co"], &["Tập thể dục thôi!", "Vận động cho khỏe nào!"], Act::Exercise(None)),
    act(&["choi game di", "danh game di", "choi game"], &["Chơi game thôi! {U} xem {me} chơi nha!"], Act::Gaming),
    act(&["lam dep di", "trang diem", "chai toc", "soi guong", "lam dep"], &["Để {me} làm đẹp một chút nha!"], Act::Beauty),
    act(&["thay do", "thay quan ao", "doi do", "mac do moi", "thay do di"], &["Thay đồ mới nè!", "Để {me} thay bộ khác nha!"], Act::Dress),
    act(&["choi bong", "nem bong", "choi voi em", "choi voi minh", "choi voi to", "choi di"], &["Chơi thôi! {U} ném bóng nha!", "Yeah! Chơi nào!"], Act::Ball),
    act(&["ngoi xuong", "ngoi di", "ngoi yen"], &["Dạ, {me} ngồi ngoan đây."], Act::Sit),
    act(&["nam xuong", "nam di"], &["Nằm thì nằm!"], Act::Lie),
];

/// Feelings the user tells about; the pet asks why and listens.
const FEELINGS: &[Rule] = &[
    Rule {
        keys: &["huhu", "hu hu", "huhuhu", "hic", "hix", "hichic", "buồn", "buon qua", "chán", "khóc", "tủi", "tủi thân", "cô đơn", "thất tình", "thất vọng", "nản", "chán đời", "bế tắc", "muốn khóc", "đau lòng", "sad"],
        marks: true,
        say: &[
            "Sao vậy {u}? Có chuyện gì buồn kể {me} nghe được không?",
            "{U} buồn hả? Ai làm {u} buồn vậy?",
            "Ôi... sao thế {u}? {Me} ở đây nghe {u} nói nè.",
            "Đừng buồn mà {u}... có chuyện gì vậy?",
        ],
        ask: Some(Ask::WhySad),
        act: None,
        praised: false,
        insulted: false,
    },
    Rule {
        keys: &["haha", "hahaha", "hihi", "hehe", "kaka", "keke", "vui quá", "vui ghê", "vui", "sướng", "tuyệt vời", "hạnh phúc", "yeah", "yay", "phê", "đỉnh", "quá đã", "lol"],
        marks: true,
        say: &[
            "Có chuyện gì vui thế {u}? Kể {me} nghe với!",
            "Hihi, {u} cười gì vậy? {Me} cũng muốn biết!",
            "Thấy {u} vui là {me} vui lây! Có gì hay thế?",
        ],
        ask: Some(Ask::WhyHappy),
        act: None,
        praised: false,
        insulted: false,
    },
    Rule {
        keys: &["tức", "bực", "điên", "cáu", "bực mình", "tức quá", "ức chế", "khó chịu", "điên quá", "ghét quá", "phát điên"],
        marks: true,
        say: &["Ai làm {u} bực vậy? Kể {me} nghe đi!", "Bình tĩnh nào {u}... có chuyện gì thế?", "Úi, {u} đang giận hả? Sao vậy?"],
        ask: Some(Ask::WhyAngry),
        act: None,
        praised: false,
        insulted: false,
    },
    Rule {
        keys: &["mệt", "mệt quá", "mệt mỏi", "đuối", "kiệt sức", "uể oải", "oải", "mệt xỉu", "stress", "áp lực", "căng thẳng", "deadline"],
        marks: true,
        say: &["{U} mệt lắm hả? Hôm nay làm nhiều việc lắm à?", "Thương {u} ghê... sao mệt vậy?", "Có chuyện gì làm {u} áp lực thế?"],
        ask: Some(Ask::WhyTired),
        act: None,
        praised: false,
        insulted: false,
    },
    Rule {
        keys: &["sợ", "sợ quá", "lo", "lo lắng", "lo quá", "hồi hộp", "run quá", "sợ hãi"],
        marks: true,
        say: &["{U} lo chuyện gì vậy? Kể {me} nghe đi.", "Đừng sợ, có {me} ở đây mà. Chuyện gì thế {u}?"],
        ask: Some(Ask::WhyScared),
        act: None,
        praised: false,
        insulted: false,
    },
];

/// Everything else the pet understands, in order.
const RULES: &[Rule] = &[
    // The user tells their name (handled in code), the user's own plans.
    r(&["di ngu day", "ngu day", "toi di ngu", "minh di ngu", "anh di ngu", "chi di ngu", "di ngu nhe", "chuc ngu ngon", "ngu ngon", "good night", "goodnight"], &["Chúc {u} ngủ thật ngon nha! Mơ đẹp nhé!", "Ngủ ngon {u}! Mai gặp lại nha!", "{U} ngủ ngon, {me} canh màn hình cho!"]),
    r(&["chao buoi sang", "good morning", "buoi sang vui ve"], &["Chào buổi sáng {u}! Hôm nay mình cùng cố gắng nha!", "Sáng rồi! Chúc {u} một ngày tuyệt vời!"]),
    r(&["chao buoi toi", "buoi toi vui ve"], &["Chào buổi tối {u}! Hôm nay {u} thế nào?"]),
    r(&["tam biet", "bye", "bai bai", "pai pai", "di day", "gap lai sau", "hen gap lai", "toi di day", "minh di day"], &["Tạm biệt {u}! Nhớ quay lại sớm nha!", "Bye bye {u}! {Me} sẽ nhớ {u} lắm!", "Đi cẩn thận nha {u}!"]),
    r(&["xin chao", "chao em", "chao ban", "chao cau", "chao", "hello", "hi", "hey", "alo", "helo", "hii"], &["Chào {u}! Hôm nay {u} thế nào?", "Hi {u}! {Me} đợi {u} nãy giờ đó!", "A, {u} đây rồi! Chào {u}!"]),
    r(&["cam on", "thank", "thanks", "tks", "thank you", "cam on nhe", "cam on em", "cam on ban"], &["Không có gì đâu {u}!", "Hì hì, có gì đâu!", "{U} khách sáo quá à!"]),
    r(&["xin loi", "sorry", "minh xin loi", "anh xin loi", "chi xin loi", "toi xin loi"], &["Không sao đâu {u}, {me} không giận đâu!", "Hì, {me} tha lỗi cho {u} rồi!"]),
    // About the pet.
    r(&["em la ai", "ban la ai", "cau la ai", "may la ai", "ten gi", "ten la gi", "ten cua em", "ten cua ban", "ten em la gi"], &["{Me} là {name} nè!", "{Me} tên là {name}, {u} nhớ chưa?", "{Name} đây! Người bạn nhỏ của {u}!"]),
    r(&["may tuoi", "bao nhieu tuoi", "tuoi gi"], &["{Me} mới được sinh ra trên máy của {u} thôi, còn nhỏ lắm!", "Bí mật nha! Nhưng {me} còn trẻ lắm đó!"]),
    r(&["em la nguoi hay may", "em co that khong", "ban co that khong", "la robot", "la ai thuc", "la bot", "em la bot"], &["{Me} là bạn nhỏ sống trong máy của {u} đó! Thật hay không thì {me} vẫn thương {u} thật!", "{Me} là pet của {u} mà, hihi."]),
    r(&["em thich gi", "ban thich gi", "so thich", "thich lam gi", "cau thich gi"], &["{Me} thích được {u} vuốt đầu, chơi game và... ăn ngon!", "{Me} thích ngồi xem {u} làm việc, với cả chơi bóng nữa!"]),
    r(&["mon an yeu thich", "thich an gi", "thich an mon gi"], &["{Me} thích ăn cá với trà sữa! Còn {u}?", "Món gì {u} cho {me} cũng thích hết!"]),
    r(&["mau yeu thich", "thich mau gi", "mau gi"], &["{Me} thích màu hồng với màu xanh da trời!"]),
    r(&["dang nghi gi", "nghi gi the", "nghi gi vay"], &["{Me} đang nghĩ không biết {u} có vui không đó.", "{Me} đang nghĩ tối nay ăn gì, hihi."]),
    r(&["em co buon khong", "ban co buon khong", "co vui khong", "em co vui khong"], &["Có {u} nói chuyện là {me} vui lắm!", "{Me} vui mà, còn {u} thì sao?"]),
    r(&["biet lam gi", "lam duoc gi", "em biet gi", "ban biet gi"], &["{Me} biết làm việc, tập thể dục, chơi game, nấu... à không, ăn thôi! Với cả nói chuyện với {u} nữa!", "Nhiều lắm! Gõ phím, nhảy dây, chơi game, làm đẹp... {u} muốn xem cái nào?"]),
    r(&["hat di", "hat cho", "hat mot bai", "hat nghe"], &["La la la~ Một con vịt xòe ra hai cái cánh~ Hihi!", "Ò e í e~ {me} hát dở lắm, {u} đừng cười nha!"]),
    r(&["chuyen cuoi", "ke chuyen cuoi", "chuyen hai", "dua di", "lam toi cuoi", "lam minh cuoi"], &["__joke"]),
    r(&["ke chuyen", "ke gi di", "noi gi di", "tam su", "ke cho nghe"], &["__story"]),
    r(&["do vui", "cau do", "do em", "do ban"], &["Đố {u}: Con gì đầu dê mình ốc? ... Con dốc! Hihi.", "Đố {u}: Cái gì đen khi mua, đỏ khi dùng, xám khi vứt? ... Than đó!", "Đố {u}: Cái gì càng chơi càng ra nước? ... Cờ tướng! Vì 'ra nước' đi mà!"]),
    // Love, compliments, insults.
    Rule {
        keys: &[
            "yêu em", "yêu bạn", "yêu cậu", "thương em", "thương bạn", "yêu", "thương", "nhớ em", "nhớ bạn", "nhớ cậu", "thích em",
            "thích bạn", "thích cậu", "yeu em", "yeu ban", "yeu cau", "thuong em", "nho em", "nho ban", "thich em", "thich ban", "iu",
        ],
        marks: true,
        say: &["{Me} cũng thương {u} nhiều lắm!", "Hì hì... {me} ngại quá à!", "Thật hả? {Me} vui quá trời luôn!", "{Me} cũng nhớ {u} lắm đó!"],
        ask: None,
        act: None,
        praised: true,
        insulted: false,
    },
    Rule {
        keys: &["de thuong", "xinh", "dep", "gioi", "ngoan", "cute", "dang yeu", "dinh", "dep trai", "xinh gai", "tuyet", "pro", "thong minh", "gioi qua", "hay qua", "ok lam"],
        marks: false,
        say: &["Hì hì... {u} khen quá {me} ngại đó!", "Thật hả {u}? Cảm ơn nha!", "Ơ... {me} đỏ mặt rồi nè!", "{U} cũng dễ thương lắm!"],
        ask: None,
        act: None,
        praised: true,
        insulted: false,
    },
    Rule {
        keys: &["ngu", "xấu", "ghét", "đồ tệ", "phiền", "biến đi", "cút", "im đi", "làm phiền", "đồ ngốc", "ngốc", "dở", "vô dụng", "đáng ghét", "chán em", "ghét em"],
        marks: true,
        say: &["Huhu... sao {u} nói vậy...", "{Me} buồn đó nha...", "Hứ! {Me} giận {u} rồi!", "{Me} có làm gì sai đâu mà..."],
        ask: None,
        act: None,
        praised: false,
        insulted: true,
    },
];

/// Small talk about the user's day, checked after the web lookups.
const LIFE: &[Rule] = &[
    r(&["doi qua", "doi bung", "chua an", "dang doi"], &["{U} đói thì đi ăn đi, đừng nhịn nha!", "Đi ăn gì ngon đi {u}! {Me} cũng muốn ăn!"]),
    r(&["an roi", "vua an", "an no", "no roi"], &["Giỏi quá! Ăn no mới có sức chứ!", "No rồi thì nghỉ một chút nha {u}!"]),
    r(&["om", "benh", "sot", "dau dau", "dau bung", "cam cum", "ho", "khong khoe", "met nguoi"], &["Ôi, {u} nhớ uống thuốc và nghỉ ngơi nha! {Me} lo lắm đó.", "Thương {u} quá... uống nhiều nước, ngủ sớm nha!"]),
    r(&["di hoc", "hoc bai", "on thi", "thi cu", "kiem tra", "bai tap", "lam bai tap"], &["Cố lên {u}! {Me} tin {u} làm được!", "Học chăm thế! Nhớ nghỉ giữa giờ nha {u}."]),
    r(&["di lam", "lam viec", "cong viec", "hop", "sep giao", "tang ca", "overtime", "ot"], &["Cố lên {u}! Làm xong rồi nghỉ ngơi nha!", "{U} làm việc chăm quá, {me} tự hào ghê!"]),
    r(&["cuoi tuan", "nghi le", "duoc nghi", "di choi", "du lich"], &["Yeah! Đi chơi vui vẻ nha {u}! Nhớ kể {me} nghe!", "Nghỉ ngơi thật thoải mái nha {u}!"]),
    r(&["chan qua", "khong co gi lam", "buon chan", "ran qua", "ranh"], &["Chán thì chơi với {me} đi {u}! Mình chơi game nha?", "Hay {u} ném bóng cho {me} chơi đi!"]),
    r(&["buon ngu", "ngai ngu", "muon ngu", "thuc khuya"], &["Buồn ngủ thì đi ngủ sớm nha {u}, đừng thức khuya!", "{U} ngủ một giấc đi, {me} canh cho!"]),
    r(&["mua", "troi mua", "lanh qua", "nong qua", "troi nong", "troi lanh"], &["{U} nhớ giữ ấm/giữ mát nha!", "Thời tiết thất thường quá, {u} giữ sức khỏe nha!"]),
    // Short answers and sounds.
    r(&["ok", "oke", "okay", "uk", "uh", "u", "um", "uhm", "vang", "da", "a", "ah", "the a", "vay a", "the ha", "vay ha", "roi", "duoc"], &["Ừm ừm!", "Vậy hả {u}!", "Hì hì.", "Dạ!"]),
    r(&["hmm", "hm", "hmmm", "ua", "sao"], &["Sao thế {u}? Có gì muốn nói với {me} à?", "Hửm?"]),
];

/// Topics that always need fresh facts from the web.
const LOOKUP: &[&str] = &[
    "thoi tiet", "nhiet do", "du bao", "troi co mua", "tin tuc", "tin moi", "thoi su", "gia vang", "ty gia", "ti gia", "gia xang",
    "gia bao nhieu", "bao nhieu tien", "chung khoan", "ket qua", "ti so", "ty so", "lich thi dau", "cach lam", "cach nau", "huong dan",
    "cong thuc", "nghia la", "dinh nghia", "dich sang", "tieng anh la", "dan so", "thu do", "mua o dau", "bao xa", "weather", "news",
    "how to", "what is", "review",
];

/// Question words that need the web unless the question is about the pet or the user.
const LOOKUP_WEAK: &[&str] = &[
    "la gi", "la ai", "o dau", "tai sao", "vi sao", "nhu the nao", "khi nao", "nam nao", "bao nhieu", "lich su", "what", "how", "why",
    "who", "where", "when",
];

/// Said when nothing matched: keeps the conversation going without leaving the desktop.
const CHATTER: &[&str] = &[
    "Ừm, {me} đang nghe nè, kể tiếp đi {u}!",
    "Thật hả? Rồi sao nữa {u}?",
    "Hì, {me} hiểu mà.",
    "Nghe hay ghê! {U} kể nữa đi!",
    "{U} nói gì {me} cũng thích nghe hết!",
    "Hmm... {me} chưa hiểu lắm, nhưng {me} vẫn ở đây với {u} nè!",
    "Vậy à? {U} thấy sao về chuyện đó?",
    "Hihi, {u} vui tính ghê!",
];

const MEOWS: &[&str] = &["Meo~", "Meow!", "Meoww", "Meow meow!", "Meowwww...", "Mew?", "Mrrr... meow", "Meo meo!", "Mew mew~", "Meeeow!"];
const MEOWS_SAD: &[&str] = &["Meow...", "Mew... mew...", "Meowww...", "Mrrr..."];
const MEOWS_HAPPY: &[&str] = &["Meow meow!", "Meeeow~!", "Mew! Mew!", "Purrr... meow!"];
const WOOFS: &[&str] = &["Gâu!", "Gâu gâu!", "Gâu~", "Ẳng ẳng!", "Gâu? Gâu!", "Gừ... gâu!", "Gâuuu~"];
const WOOFS_SAD: &[&str] = &["Ư ử...", "Ẳng...", "Hức hức...", "Gâu..."];
const WOOFS_HAPPY: &[&str] = &["Gâu gâu gâu!", "Gâu! Gâu!", "*vẫy đuôi tít*", "Ẳng ẳng~!"];
const SQUEAKS: &[&str] = &["Chít!", "Chít chít~", "*khụt khịt*", "*vểnh tai*", "Chít?"];
const SQUEAKS_SAD: &[&str] = &["*cụp tai*", "Chít...", "*khịt khịt...*"];
const SQUEAKS_HAPPY: &[&str] = &["*nhảy tưng tưng*", "Chít chít!", "*vẫy tai*"];
const CLICKS: &[&str] = &["Tắc tắc!", "Tắc!", "Tặc tặc tặc~", "*le lưỡi*", "Tắc?"];
const CLICKS_SAD: &[&str] = &["Tắc...", "*nằm im thin thít*", "Tặc..."];
const CLICKS_HAPPY: &[&str] = &["Tắc tắc tắc!", "*ngoe nguẩy đuôi*", "Tặc tặc~!"];
const RUSTLES: &[&str] = &["*sột soạt*", "*vẫy râu*", "Xì xì!", "*rột roạt*", "*ngó nghiêng*"];
const RUSTLES_SAD: &[&str] = &["*cụp râu*", "*sột... soạt...*", "Xì..."];
const RUSTLES_HAPPY: &[&str] = &["*vẫy râu lia lịa*", "*chạy vòng vòng*", "Xì xì xì!"];
const HISSES: &[&str] = &["Xì xì~", "*thè lưỡi*", "Xìììì!", "*trườn trườn*", "Xì?"];
const HISSES_SAD: &[&str] = &["*cuộn tròn lại*", "Xì...", "*gục đầu lên đuôi*"];
const SQUAWKS: &[&str] = &["Ráaa!", "Xin chàoo!", "Vẹt đẹp trai!", "*nghiêng đầu*", "Ráa? Ráa!", "Ăn hạt! Ăn hạt!"];
const SQUAWKS_SAD: &[&str] = &["*xù lông*", "Ráa...", "Vẹt buồn...", "*rúc đầu vào cánh*"];
const SQUAWKS_HAPPY: &[&str] = &["*vỗ cánh phành phạch*", "Ráaa ráaa!", "Giỏi quá! Giỏi quá!", "*nhún nhảy*"];
const QUACKS: &[&str] = &["Cạp cạp!", "Quạc!", "Cạp?", "*rỉa lông*", "Quạc quạc quạc!", "*lạch bạch*"];
const QUACKS_SAD: &[&str] = &["Quạc...", "*rúc mỏ vào cánh*", "Cạp... cạp...", "*cụp đuôi*"];
const QUACKS_HAPPY: &[&str] = &["Cạp cạp cạp!", "*vẫy đuôi*", "*vỗ cánh*", "Quạc quạc!"];
const HISSES_HAPPY: &[&str] = &["*lắc lư đầu*", "Xì xì xì~!", "*quấn lấy tay bạn*"];

fn lines(t: Topic) -> &'static [&'static str] {
    use Topic::*;
    match t {
        Intro => &[
            "Chào {u}! {Me} là {name}. Từ giờ {me} sẽ ở đây cùng {u} nhé!",
            "Xin chào {u}! {Me} tên là {name}, rất vui được làm quen!",
        ],
        Morning => &[
            "Chào buổi sáng {u}! Chúc {u} một ngày thật tốt lành!",
            "{U} ơi, sáng rồi! Hôm nay mình cùng cố gắng nha!",
            "Buổi sáng vui vẻ nha {u}! {U} ăn sáng chưa?",
            "Dậy rồi hả {u}? Uống ly nước cho tỉnh táo nè!",
        ],
        Noon => &["Trưa rồi {u} ơi, nhớ ăn trưa nha!", "{U} ơi, nghỉ trưa một chút đi, {me} canh máy cho!", "Ăn trưa chưa {u}? Đừng bỏ bữa nha!"],
        Afternoon => &["Chiều rồi, {u} có mệt không?", "Buổi chiều cố lên nha {u}!", "Uống ly trà chiều không {u}?"],
        Evening => &["Tối rồi {u} ơi, hôm nay của {u} thế nào?", "{U} ơi, ăn tối chưa đó?", "Tối nay {u} định làm gì?"],
        LateNight => &[
            "Khuya lắm rồi {u} ơi, đi ngủ sớm đi nha...",
            "{U} thức khuya quá đó, giữ sức khỏe nha!",
            "Muộn rồi, {me} buồn ngủ quá... {u} cũng nghỉ đi nhé?",
        ],
        CheckIn => &[
            "{U} ơi, hôm nay {u} có mệt không?",
            "{U} đang bận lắm à?",
            "{U} ăn gì chưa vậy?",
            "Hôm nay của {u} có gì vui không?",
        ],
        Story => &[
            "Hôm qua {me} mơ thấy một con cá to bằng cái màn hình luôn đó!",
            "{Me} vừa đếm được 37 cái icon trên màn hình của {u} đó, hihi.",
            "{U} biết không, {me} thích nhất là lúc {u} vuốt đầu {me}.",
            "Hồi nãy {me} định leo lên cửa sổ kia mà bị trượt chân, may không ai thấy...",
            "Có lần {me} đuổi theo con trỏ chuột cả buổi mà không bắt được, tức ghê!",
            "{Me} nghe nói uống đủ nước thì da đẹp đó, nên {me} uống cả ngày luôn!",
        ],
        Joke => &[
            "Tại sao máy tính hay bị lạnh? Vì nó để Windows mở suốt đó!",
            "Cái gì càng lấy đi lại càng to? Cái lỗ đó! Hihi.",
            "Lập trình viên đi ngủ có 2 câu: 'Lỗi sửa xong rồi' và 'Sao lại lỗi nữa'.",
            "Con mèo nói gì khi gặp bug? Meo... meo-ry leak!",
            "Tại sao con cá không biết nói? Vì miệng nó toàn nước! Hihi.",
            "Con gì càng to càng nhỏ? Con cua... à nhầm, con số âm! Hehe.",
        ],
        InvitePlay => &[
            "{U} ơi, chơi với {me} một chút được không?",
            "{U} ơi, mình chơi game cùng nhau nha!",
            "Chán quá à, {u} ném bóng cho {me} đi!",
        ],
        Happy => &["Hôm nay {me} vui ghê!", "{Me} thích ở cùng {u} lắm!", "Yeah! Một ngày tuyệt vời!"],
        Hungry => &["{U} ơi, {me} đói bụng quá...", "Bụng {me} kêu ọc ọc rồi nè {u}..."],
        Dirty => &["{Me} hơi bẩn rồi, cho {me} đi tắm nha {u}!", "Ui, người {me} có mùi rồi..."],
        Sleepy => &["{Me} buồn ngủ quá {u} ơi...", "Ngáp... {me} muốn ngủ một chút."],
        RestEyes => &[
            "{U} ơi, ngồi lâu rồi đó, nghỉ mắt một chút đi!",
            "{U} làm việc lâu quá rồi, đứng dậy vươn vai cùng {me} nè!",
        ],
        Water => &["{U} nhớ uống nước nha!", "Uống một ngụm nước đi {u} ơi!"],
        WorkStart => &["Bắt đầu làm việc thôi!", "{Me} đi làm kiếm xu đây!"],
        WorkChat => &[
            "Việc nhiều quá {u} ơi...",
            "{U} ơi, {me} đang cố gắng lắm đó!",
            "Gõ gõ gõ... sắp xong rồi!",
            "Hmm, đoạn này khó ghê...",
        ],
        WorkDone => &["{U} ơi, {me} làm xong việc rồi!", "Xong việc! {Me} được nghỉ chưa {u}?"],
        Yummy => &["Ngon quá đi!", "Món này ngon ghê {u} ơi!", "Ngon tuyệt cú mèo!"],
        Dislike => &["Ơ... món này {me} không thích lắm...", "Hơi khó ăn nha..."],
        Full => &["No căng bụng rồi! Cảm ơn {u} nha!", "Ăn no rồi, {me} vui quá!"],
        BathDone => &["Thơm tho sạch sẽ rồi!", "Tắm xong sảng khoái ghê!"],
        GoodNight => &["Chúc {u} ngủ ngon nha...", "{Me} đi ngủ đây, {u} cũng nghỉ sớm nha."],
        GoodMorning => &["Oáp... {me} dậy rồi nè {u}!", "Ngủ ngon quá, chào {u}!"],
        GameStart => &["Chơi thôi! {U} đừng thua nha!", "{Me} sẽ không nhường {u} đâu!"],
        GameWin => &["Yeah! {Me} thắng rồi!", "Thắng rồi! {Me} giỏi không {u}?"],
        GameLose => &["Huhu, {me} thua rồi...", "Ván sau {me} sẽ thắng cho xem!"],
        ExerciseDone => &["Phù, mệt quá mà khỏe ghê!", "Tập xong rồi, mồ hôi đầm đìa luôn!"],
        Beauty => &["{Me} đi làm đẹp một chút nha!", "Để {me} chải tóc cái đã!"],
        Selfie => &["Chụp một tấm nè! Tách!", "{U} xem {me} có xinh không?"],
        Dressed => &["{U} thấy bộ đồ mới của {me} thế nào?", "Thay đồ mới rồi nè!"],
        Waiting => &["{U} ơi...", "{Me} ngồi đây chờ {u} nha."],
        Bored => &["Chán quá đi...", "Hôm nay {u} bận lắm à?", "Haiz..."],
        BathTime => &["Người {me} có mùi rồi, {me} đi tắm đây!", "Đi tắm thôi, bẩn quá rồi!", "{Me} đi tắm chút nha {u}!"],
        Cold => &["Đừng lại gần {me}...", "{Me} không muốn chơi với {u} đâu.", "Hừm... {u} chỉ toàn làm {me} buồn.", "Để {me} yên một lát đi..."],
        Fond => &["{Me} thương {u} nhất trên đời!", "Có {u} ở đây {me} vui lắm!", "{U} là người tốt nhất của {me} đó!", "Ở cạnh {u} hoài cũng được!"],
        Dizzy => &["Chóng mặt quá... trời đất quay vòng vòng...", "Ơ... sao có tới ba {u} vậy?", "Đừng lắc {me} nữa mà...", "Ui da... {me} xỉu mất..."],
        Sick => &["Ọe... {u} lắc {me} tới nôn luôn rồi...", "Ư... {me} mệt quá, đừng lắc nữa...", "Ọe... bụng {me} trống rỗng rồi..."],
        Fart => &["Ơ... không phải {me} đâu nha!", "Hì hì... xin lỗi {u}...", "Ai vừa... à không có gì!", "Ăn hơi no quá..."],
        Lonely => &["{Me} hơi buồn một chút...", "{Me} đợi {u} lâu lắm rồi...", "{U} ơi, chơi với {me} một chút được không?"],
        Crying => &["Huhu... {u} đâu rồi...", "Hức... {me} nhớ {u}..."],
        Reunion => &["{U} quay lại rồi! {Me} vui quá!", "A! {U} về rồi! {Me} nhớ {u} lắm đó!"],
        Shy => &["Hì hì... {u} cứ trêu {me}...", "Ơ... {me} ngại quá à...", "Thật hả {u}? {Me} vui lắm!"],
        Petted => &["Hì hì, nhột quá!", "Thích ghê!", "{U} vuốt nữa đi!"],
        Annoyed => &["Thôi mà {u}!", "Đừng trêu {me} nữa!", "Hứ!"],
        Shopping => &["Đi mua sắm không? Đi đi!", "Nghe nói đang giảm giá đó, đi thôi!", "Hôm nay mình đi dạo phố nha!"],
        ShoppingDone => &["Mua được bao nhiêu là đồ!", "Hết tiền rồi... nhưng mà vui!", "Cái váy này đẹp ghê ha!"],
        Argue => &["Sao lại làm thế hả!", "Hứ! Không thèm nói chuyện nữa!", "Rõ ràng là lỗi của cậu!", "Lúc nào cũng vậy hết!", "Nói lý chút đi chứ!"],
        MakeUp => &["Thôi, mình làm lành nhé!", "Xin lỗi mà...", "Hì, giận chút xíu thôi!"],
        Date => &["Mình đi dạo nhé!", "Nắm tay nè~", "Hôm nay đẹp trời ghê!"],
        WalkDog => &["Đi dạo thôi nào!", "Đi chơi nào bé ơi!", "Đi từ từ thôi nha!"],
        BeautyTogether => &["Làm đẹp cùng nhau nào!", "Màu son này hợp không?", "Chụp chung một tấm nha!"],
        MusicCalm => &["Hmm hmm~ bài này nghe nhẹ lòng ghê...", "La la... {me} ngân nga theo nè ♪", "Nhạc êm quá {u} ơi...", "Ư hừm hừm~ ♪"],
        SadSong => &["Bài này buồn quá {u} ơi...", "Nghe mà muốn khóc luôn á...", "Hức... sao nhạc buồn vậy..."],
        MusicSway => &["Nhạc hay nè, lắc lư theo thôi ♪", "{U} ơi, bài này bắt tai ghê!", "Gật gù gật gù~"],
        MusicDance => &["Nhạc lên! Quẩy thôi {u} ơi!", "Không nhảy thì phí bài này lắm!", "Nhìn {me} nhảy nè {u}!", "Lên nhạc là phải lên đồ!"],
        MusicHouse => &["Bật đèn lên! Bay thôi!", "Nhạc house đây rồi, quẩy tung nóc!", "Ánh đèn này đúng chất bar luôn!", "Nhún theo nhịp nào {u}!"],
        DanceTired => &["Phù... mệt quá, {me} ngồi lắc lư thôi...", "Nhảy nhiều đói bụng ghê {u} ơi...", "Hết pin rồi, cho {me} nghỉ chút..."],
        MusicOver => &["Hết nhạc rồi à? Vui ghê!", "Cảm ơn {u} đã bật nhạc cho {me}!", "Diễn xong! {U} vỗ tay cho {me} đi!"],
        Gift => &["Tặng {u} nè!", "{Me} có quà cho {u} đó!"],
        Greet => &[
            "Hi {u}!",
            "Hello {u}!",
            "Hi hi {u}~",
            "Hế lô {u}!",
            "Yo {u}!",
            "Xin chào {u} nha!",
            "{U} ơi, chào nha!",
            "Nhìn {me} nè {u}!",
            "Hello hello! {U} có nhớ {me} không?",
            "Ê {u}! Hi!",
        ],
        Search => &["Đợi {me} tìm hiểu một chút nhé!", "Câu này để {me} tra trên mạng cho {u} nha!"],
        Startled => &["Á! Giật cả mình!", "Ui, {u} làm {me} hết hồn!"],
        Chatter => &[
            "Hi!",
            "Hello~",
            "Hi hi!",
            "Hello hello!",
            "Hế lô!",
            "Bla bla bla...",
            "Blah blah blah~",
            "La la la~",
            "Tra la la ♪",
            "Lá la là... ♪",
            "Hmm hmm hmm~",
            "Tèn ten!",
            "Ơ kìa...",
            "Ủa?",
            "Ồ!",
            "Hehe.",
            "Hihi~",
            "Chà chà...",
            "Ối dồi ôi!",
            "Ê hê hê!",
            "Ừm... ừm...",
            "Yo yo!",
            "Ahihi.",
            "Bùm chíu bùm chíu~",
            "Hôm nay trời đẹp ghê!",
            "Làm gì bây giờ ta...",
            "Bla bla... à quên mất định nói gì rồi.",
            "{Me} là {name} nè, bla bla bla!",
            "Hello thế giới!",
            "Tíc tắc tíc tắc...",
        ],
    }
}

/// Answers to what the user tells after the pet asked "why?".
fn follow_up(a: Ask, t: &str) -> &'static [&'static str] {
    let about = |keys: &[&str]| has(t, keys);
    match a {
        Ask::WhySad if about(&["gia dinh", "bo me", "cai nhau", "ba me", "bo", "me", "ba"]) => &[
            "Chuyện gia đình khó nói lắm... {u} cứ từ từ, mọi chuyện sẽ ổn thôi.",
            "{Me} ôm {u} một cái nè. Người nhà vẫn thương {u} mà.",
        ],
        Ask::WhySad if about(&["nguoi yeu", "chia tay", "that tinh", "crush", "ban gai", "ban trai", "vo", "chong", "nguoi ay"]) => &[
            "Ôm {u} một cái nè... chuyện tình cảm khó lắm, nhưng {u} xứng đáng được yêu thương mà.",
            "Thương {u} quá... ai làm {u} buồn là không biết quý {u} rồi!",
        ],
        Ask::WhySad if about(&["sep", "cong viec", "cong ty", "deadline", "bi mang", "bi la", "nghi viec", "that nghiep", "luong"]) => &[
            "Công việc áp lực ghê... {u} đã cố gắng nhiều rồi, nghỉ một chút nha.",
            "{U} làm tốt lắm rồi, chuyện ở chỗ làm rồi sẽ qua thôi. {Me} ủng hộ {u}!",
        ],
        Ask::WhySad if about(&["thi", "diem", "truot", "rot", "hoc", "bai kiem tra"]) => &[
            "Một bài thi không nói lên tất cả đâu {u}. Lần sau mình làm tốt hơn nha!",
            "Không sao đâu {u}, {u} đã cố gắng rồi mà. {Me} tin {u}!",
        ],
        Ask::WhySad if about(&["tien", "het tien", "no", "mat tien"]) => &[
            "Chuyện tiền bạc làm người ta lo lắm... {u} bình tĩnh, rồi sẽ có cách mà!",
        ],
        Ask::WhySad if about(&["khong co gi", "khong sao", "thoi", "ko co gi"]) => &[
            "Vậy thôi, nhưng nếu muốn kể thì {me} luôn ở đây nha {u}.",
        ],
        Ask::WhySad => &[
            "{Me} hiểu rồi... thương {u} ghê. Có {me} ở đây với {u} mà!",
            "Ôm {u} một cái thật chặt! Mọi chuyện rồi sẽ ổn thôi.",
            "Buồn thì cứ nói với {me} nha, {me} nghe hết. {U} không một mình đâu!",
        ],
        Ask::WhyHappy => &[
            "Wow, tuyệt quá! {Me} vui lây luôn đó!",
            "Hay quá đi! Chúc mừng {u} nha!",
            "Yeah! Thấy {u} vui là {me} vui nhất!",
        ],
        Ask::WhyAngry => &[
            "Hít thở sâu nào {u}... {me} đứng về phía {u}!",
            "Bực thật đó! Thôi, {u} uống miếng nước, chơi với {me} cho đỡ bực nha.",
            "Đừng để chuyện đó làm hỏng ngày của {u} nha!",
        ],
        Ask::WhyTired => &[
            "Vất vả cho {u} rồi... làm xong thì nghỉ ngơi thật nhiều nha!",
            "{U} giỏi lắm đó! Đứng dậy vươn vai với {me} một chút nè.",
        ],
        Ask::WhyScared => &["Không sao đâu {u}, mình bình tĩnh từng chút một nha. {Me} ở đây mà!", "{U} sẽ làm được! {Me} tin {u}!"],
        _ => &["Ừm ừm!"],
    }
}

impl Talker {
    pub fn new(persona: Persona) -> Self {
        Talker { persona, last: Vec::new(), ask: None, user_name: None, turns: 0 }
    }

    /// Fills in names and forms of address; `{U}`/`{Me}` start with a capital letter.
    fn fill(&self, t: &str) -> String {
        let p = &self.persona;
        let name = if p.name.is_empty() { cap(&p.me) } else { p.name.clone() };
        let user = self.user_name.clone().unwrap_or_else(|| p.user.clone());
        t.replace("{U}", &cap(&user))
            .replace("{u}", &user)
            .replace("{Me}", &cap(&p.me))
            .replace("{me}", &p.me)
            .replace("{Name}", &cap(&name))
            .replace("{name}", &name)
    }

    /// Personality shows in small touches at the start or end of a sentence.
    fn flavor(&self, s: String, rng: &mut Rng) -> String {
        if !rng.chance(0.3) {
            return s;
        }
        let (pre, post): (&[&str], &[&str]) = match self.persona.personality {
            Personality::Lazy => (&["Oáp... ", "Ừm... "], &["...", " Lười quá."]),
            Personality::Active => (&["Nào! ", "Yeah! "], &[" Đi thôi!", "!"]),
            Personality::Playful => (&["Hihi, ", "Hehe, "], &[" Hihi!", " Nha nha!"]),
            Personality::Shy => (&["Ừm... ", "À... "], &["...", " Hì."]),
            Personality::Clingy => (&["", ""], &[" Nha nha!", " Đừng bỏ {me} nha!"]),
            Personality::Aloof => (&["Hừm. ", ""], &[" Thế thôi.", "."]),
        };
        let i = (rng.next_u64() % 2) as usize;
        if rng.chance(0.5) {
            format!("{}{s}", pre[i])
        } else {
            let p = self.fill(post[i]);
            if p.starts_with(' ') {
                // A whole extra sentence after the line.
                let end = if s.ends_with(['.', '!', '?', '~']) { "" } else { "!" };
                format!("{s}{end}{p}")
            } else if s.ends_with(['.', '!']) {
                format!("{}{p}", s.trim_end_matches(['.', '!']))
            } else {
                s
            }
        }
    }

    /// Picks one of `l` (not the one used last time for `id`) and fills it in.
    fn pick(&mut self, id: usize, l: &[&str], rng: &mut Rng) -> String {
        let prev = self.last.iter().find(|(t, _)| *t == id).map(|x| x.1);
        let mut i = (rng.next_u64() % l.len() as u64) as usize;
        if Some(i) == prev && l.len() > 1 {
            i = (i + 1) % l.len();
        }
        self.last.retain(|(t, _)| *t != id);
        self.last.push((id, i));
        self.fill(l[i])
    }

    fn meow(&mut self, rng: &mut Rng, sad: bool, happy: bool) -> String {
        let (plain, sadl, happyl) = match self.persona.species {
            Species::Cat => (MEOWS, MEOWS_SAD, MEOWS_HAPPY),
            Species::Dog => (WOOFS, WOOFS_SAD, WOOFS_HAPPY),
            Species::Rabbit => (SQUEAKS, SQUEAKS_SAD, SQUEAKS_HAPPY),
            Species::Lizard => (CLICKS, CLICKS_SAD, CLICKS_HAPPY),
            Species::Roach => (RUSTLES, RUSTLES_SAD, RUSTLES_HAPPY),
            Species::Snake => (HISSES, HISSES_SAD, HISSES_HAPPY),
            Species::Parrot => (SQUAWKS, SQUAWKS_SAD, SQUAWKS_HAPPY),
            Species::Duck => (QUACKS, QUACKS_SAD, QUACKS_HAPPY),
        };
        let l = if sad { sadl } else if happy { happyl } else { plain };
        self.pick(9000 + self.persona.species as usize * 3 + sad as usize + 2 * happy as usize, l, rng)
    }

    /// A line for `topic`, not the same as the last one used for it.
    pub fn line(&mut self, topic: Topic, rng: &mut Rng) -> String {
        if self.persona.animal {
            use Topic::*;
            let sad = matches!(topic, Hungry | Dirty | Lonely | Crying | GameLose | Bored | Annoyed | Dislike);
            let sad = sad || matches!(topic, SadSong | DanceTired);
            let happy = matches!(topic, Happy | Reunion | Petted | Full | BathDone | Gift | GameWin | Yummy | MusicSway | MusicDance | MusicHouse | MusicOver);
            return self.meow(rng, sad, happy);
        }
        let l = lines(topic);
        let s = self.pick(topic as usize, l, rng);
        if topic == Topic::Search {
            return s;
        }
        let idx = self.last.iter().find(|(t, _)| *t == topic as usize).map(|x| x.1).unwrap_or(0);
        match topic {
            Topic::CheckIn => self.ask = Some([Ask::Tired, Ask::Busy, Ask::Ate, Ask::WhyHappy][idx.min(3)]),
            Topic::InvitePlay | Topic::Lonely => self.ask = Some(Ask::Play),
            _ => {}
        }
        self.flavor(s, rng)
    }

    /// Greeting that fits the time of day.
    pub fn hello(&mut self, hour: u32, rng: &mut Rng) -> String {
        let t = match hour {
            5..=10 => Topic::Morning,
            11..=13 => Topic::Noon,
            14..=17 => Topic::Afternoon,
            18..=22 => Topic::Evening,
            _ => Topic::LateNight,
        };
        self.line(t, rng)
    }

    /// The conversation ended (bubbles gone): forget the pending question.
    pub fn end(&mut self) {
        self.ask = None;
        self.turns = 0;
    }

    fn apply(&mut self, id: usize, rule: &Rule, r: &mut Reply, rng: &mut Rng) {
        r.text = match rule.say.first() {
            Some(&"__story") => self.line(Topic::Story, rng),
            Some(&"__joke") => self.line(Topic::Joke, rng),
            _ => self.pick(id, rule.say, rng),
        };
        r.act = rule.act;
        r.praised = rule.praised;
        r.insulted = rule.insulted;
        if rule.ask.is_some() {
            self.ask = rule.ask;
        }
    }

    /// Answers a chat message. Only questions that need facts (weather, news, "là gì"...) open
    /// a web search; anything else gets a conversational answer.
    pub fn reply(&mut self, input: &str, st: &Status, rng: &mut Rng) -> Reply {
        self.turns += 1;
        let mut r = Reply { text: String::new(), act: None, search: None, praised: false, insulted: false };
        if self.persona.animal {
            r.text = self.meow(rng, false, true);
            return r;
        }
        let t = fold(input);
        let raw = plain(input);
        let pending = self.ask.take();
        let words = t.split_whitespace().count();
        let yes = has(&t, &["co", "u", "uh", "um", "uhm", "ok", "oke", "okay", "dong y", "duoc", "yes", "roi", "co chu", "chac chan", "di", "dung roi", "uk"]);
        let no = has(&t, &["khong", "ko", "k", "hong", "chua", "no", "thoi", "khong muon", "de sau", "khum"]);

        // The user tells their name: the words after "tên tôi là", "mình tên là"...
        let fw: Vec<&str> = t.split_whitespace().collect();
        let ow: Vec<String> = input
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(String::from)
            .collect();
        for m in [
            &["ten", "toi", "la"][..],
            &["toi", "ten", "la"],
            &["minh", "ten", "la"],
            &["ten", "minh", "la"],
            &["goi", "toi", "la"],
            &["goi", "minh", "la"],
            &["anh", "ten", "la"],
            &["chi", "ten", "la"],
        ] {
            if let Some(i) = fw.windows(m.len()).position(|w| w == m) {
                let start = i + m.len();
                if fw.len() == ow.len() && start < ow.len() {
                    let name = ow[start..(start + 2).min(ow.len())].iter().map(|w| cap(w)).collect::<Vec<_>>().join(" ");
                    self.user_name = Some(name);
                    r.text = self.pick(8000, &["Rất vui được biết {u}! {Me} sẽ nhớ tên {u}!", "{U}! Tên đẹp ghê! {Me} nhớ rồi nha."], rng);
                    return r;
                }
            }
        }

        // Yes/no to the pet's own question.
        if let Some(a) = pending.filter(|a| matches!(a, Ask::Tired | Ask::Play | Ask::Busy | Ask::Ate) && words <= 4 && (yes || no)) {
            r.text = match (a, no) {
                (Ask::Tired, false) => self.fill("Vậy {u} nghỉ ngơi chút đi, {me} ngồi đây với {u} nè."),
                (Ask::Tired, true) => self.fill("Tốt quá! {U} khỏe là {me} vui rồi!"),
                (Ask::Busy, false) => self.fill("Vậy {me} không làm phiền nữa, {u} cố lên nha!"),
                (Ask::Busy, true) => self.fill("Thế thì chơi với {me} đi {u}!"),
                (Ask::Ate, false) => self.fill("Giỏi quá! Ăn no mới có sức chứ!"),
                (Ask::Ate, true) => self.fill("Sao chưa ăn? {U} đi ăn đi, đừng để đói nha!"),
                (_, false) => {
                    r.act = Some(if rng.chance(0.5) { Act::Gaming } else { Act::Ball });
                    self.fill("Yeah! Chơi thôi!")
                }
                (_, true) => self.fill("Vậy để lúc khác nha {u}..."),
            };
            return r;
        }

        for (i, rule) in ACTS.iter().enumerate() {
            if has(&t, rule.keys) {
                self.apply(1000 + i, rule, &mut r, rng);
                return r;
            }
        }

        // Clock and calendar, what it is doing, how it feels.
        if has(&t, &["may gio", "gio may", "bay gio la may gio", "may gio roi"]) {
            r.text = self.fill(&format!("Bây giờ là {} giờ {:02} phút nè {{u}}.", st.hour, st.minute));
            return r;
        }
        if has(&t, &["ngay may", "ngay bao nhieu", "hom nay la ngay", "thu may", "hom nay thu"]) {
            let wd = ["Chủ nhật", "thứ Hai", "thứ Ba", "thứ Tư", "thứ Năm", "thứ Sáu", "thứ Bảy"][st.weekday as usize % 7];
            r.text = self.fill(&format!("Hôm nay là {wd}, ngày {} tháng {} đó {{u}}.", st.day, st.month));
            return r;
        }
        if has(&t, &["dang lam gi", "lam gi do", "lam gi the", "lam gi vay", "em lam gi"]) {
            r.text = self.fill(&format!("{{Me}} {} nè {{u}}.", if st.doing.is_empty() { "đang ngồi chơi" } else { st.doing }));
            return r;
        }
        if has(&t, &["khoe khong", "the nao roi", "on khong", "sao roi", "co khoe", "co met khong", "co doi khong", "an chua", "em an chua"]) {
            r.text = if st.hungry {
                self.fill("{Me} hơi đói bụng... cho {me} ăn nha {u}?")
            } else if st.tired {
                self.fill("{Me} hơi mệt, chắc phải ngủ một chút.")
            } else if st.dirty {
                self.fill("{Me} khỏe, nhưng hơi bẩn rồi, muốn đi tắm ghê.")
            } else if st.sad {
                self.fill("{Me} hơi buồn... nhưng {u} nói chuyện với {me} là vui rồi.")
            } else if st.happy {
                self.pick(8001, &["Vui lắm! Hôm nay {me} thấy tuyệt ghê! Còn {u}?", "{Me} vui lắm, cảm ơn {u} đã hỏi!"], rng)
            } else {
                self.pick(8002, &["{Me} khỏe re! Còn {u} thì sao?", "Cũng ổn {u} ạ. {U} thì sao?"], rng)
            };
            self.ask = Some(Ask::WhyHappy);
            return r;
        }

        // Emoticons show a feeling even without words.
        let face = emoticon(input);
        // The answer to the pet's "why?".
        if let Some(a) = pending.filter(|a| matches!(a, Ask::WhySad | Ask::WhyHappy | Ask::WhyAngry | Ask::WhyTired | Ask::WhyScared)) {
            let new_feeling = FEELINGS.iter().any(|f| has(&raw, f.keys) || has(&t, f.keys)) && words <= 2;
            if !new_feeling {
                let l = follow_up(a, &t);
                r.text = self.pick(7000 + a as usize, l, rng);
                return r;
            }
        }
        for (i, rule) in RULES.iter().enumerate() {
            let text = if rule.marks { &raw } else { &t };
            if has(text, rule.keys) {
                self.apply(3000 + i, rule, &mut r, rng);
                return r;
            }
        }

        // Questions that need the internet (not questions about the pet or the user).
        let me = fold(&self.persona.me);
        let name = fold(&self.persona.name);
        let personal = has(&t, &["em", "ban", "cau", "may", "toi", "minh", "anh", "chi", me.trim(), name.trim()]);
        if has(&t, LOOKUP) || (has(&t, LOOKUP_WEAK) && !personal) {
            r.search = Some(input.trim().to_string());
            r.text = self.line(Topic::Search, rng);
            return r;
        }

        for (i, rule) in FEELINGS.iter().enumerate() {
            if has(&raw, rule.keys) || has(&t, rule.keys) {
                self.apply(2000 + i, rule, &mut r, rng);
                return r;
            }
        }
        if let Some(m) = face {
            let (id, l, a): (usize, &[&str], Option<Ask>) = match m {
                Mood::Sad => (2100, FEELINGS[0].say, Some(Ask::WhySad)),
                Mood::Happy => (2101, FEELINGS[1].say, Some(Ask::WhyHappy)),
                Mood::Angry => (2102, FEELINGS[2].say, Some(Ask::WhyAngry)),
                Mood::Love => (2103, &["Hì hì, {me} cũng thương {u}!", "Ơ... {me} ngại quá à! <3"], None),
            };
            r.text = self.pick(id, l, rng);
            r.praised = m == Mood::Love;
            self.ask = a;
            return r;
        }
        if has(&t, &["toi la ai", "minh la ai", "ten toi la gi", "nho ten toi"]) {
            r.text = match &self.user_name {
                Some(n) => format!("{n} chứ ai! {} nhớ mà.", cap(&self.persona.me)),
                None => self.fill("{U} là {u} của {me} chứ ai! Mà {u} chưa nói tên cho {me} biết đó."),
            };
            return r;
        }
        for (i, rule) in LIFE.iter().enumerate() {
            let text = if rule.marks { &raw } else { &t };
            if has(text, rule.keys) {
                self.apply(4000 + i, rule, &mut r, rng);
                return r;
            }
        }
        // Questions to the pet it has no answer for.
        let question = input.trim_end().ends_with('?') || has(&t, &["khong", "chua", "ha", "a", "nhi", "sao"]);
        r.text = if question {
            self.pick(8100, &["Hmm, câu này khó ghê... {u} nghĩ sao?", "Có chứ! ...Ơ mà {me} cũng không chắc lắm, hihi.", "Bí mật nha {u}!", "Để {me} nghĩ đã... {u} đoán thử xem!"], rng)
        } else {
            self.pick(8200, CHATTER, rng)
        };
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talker(user: &str, me: &str) -> Talker {
        Talker::new(Persona { name: "Mi".into(), user: user.into(), me: me.into(), personality: Personality::Clingy, animal: false, species: Species::Cat })
    }

    #[test]
    fn folds_vietnamese() {
        assert_eq!(fold("Đi NGỦ đi, Mi!"), " di ngu di mi ");
        assert!(has(&fold("Bạn tên là gì?"), &["ten la gi"]));
        assert!(!has(&plain("ngủ ngon"), &["ngu"]));
        assert!(has(&plain("đồ NGU"), &["ngu"]));
    }

    #[test]
    fn uses_the_chosen_forms_of_address() {
        let mut t = talker("chủ nhân", "em");
        let mut rng = Rng::new();
        for _ in 0..30 {
            let l = t.line(Topic::InvitePlay, &mut rng);
            assert!(l.contains("hủ nhân"), "{l}");
            assert!(!l.contains('{'), "{l}");
        }
    }

    #[test]
    fn understands_commands_compliments_and_searches_only_facts() {
        let mut t = talker("anh", "em");
        let mut rng = Rng::new();
        let st = Status { hour: 9, minute: 5, day: 3, month: 12, weekday: 4, ..Default::default() };
        assert_eq!(t.reply("Đi ngủ đi em", &st, &mut rng).act, Some(Act::Sleep));
        assert_eq!(t.reply("tập yoga nhé", &st, &mut rng).act, Some(Act::Exercise(Some(Exercise::Yoga))));
        assert_eq!(t.reply("nhảy đi em", &st, &mut rng).act, Some(Act::Dance));
        assert_eq!(t.reply("nhảy dây nhé", &st, &mut rng).act, Some(Act::Exercise(Some(Exercise::Rope))));
        assert!(t.reply("Em dễ thương quá", &st, &mut rng).praised);
        assert!(t.reply("Mấy giờ rồi?", &st, &mut rng).text.contains("9 giờ 05"));
        assert!(t.reply("Em tên là gì?", &st, &mut rng).text.contains("Mi"));
        assert!(!t.reply("em ngủ chưa", &st, &mut rng).insulted);
        assert!(t.reply("Thời tiết Hà Nội hôm nay thế nào?", &st, &mut rng).search.is_some());
        assert!(t.reply("Thủ đô của Úc là gì?", &st, &mut rng).search.is_some());
        // Chit-chat it does not know stays on the desktop.
        assert!(t.reply("xyz abc qwerty", &st, &mut rng).search.is_none());
        assert!(t.reply("hôm nay anh đi siêu thị", &st, &mut rng).search.is_none());
        assert!(t.reply("haha", &st, &mut rng).search.is_none());
    }

    #[test]
    fn asks_why_and_listens() {
        let mut t = talker("bạn", "mình");
        let mut rng = Rng::new();
        let st = Status::default();
        for sad in ["huhu", ":(", "T_T", "buồn quá", "hic"] {
            let r = t.reply(sad, &st, &mut rng);
            assert!(r.text.contains('?'), "{sad}: {}", r.text);
            let r = t.reply("sếp mắng mình", &st, &mut rng);
            assert!(r.search.is_none() && !r.text.contains('?') || r.text.len() > 10, "{}", r.text);
        }
        let r = t.reply("haha :D", &st, &mut rng);
        assert!(r.text.contains('?'));
        let r = t.reply("mình được tăng lương", &st, &mut rng);
        assert!(r.search.is_none());
    }

    #[test]
    fn remembers_names_and_its_own_question() {
        let mut t = talker("bạn", "mình");
        let mut rng = Rng::new();
        let st = Status::default();
        t.reply("tên tôi là Minh", &st, &mut rng);
        assert!(t.reply("tôi là ai?", &st, &mut rng).text.contains("Minh"));
        t.line(Topic::InvitePlay, &mut rng);
        let r = t.reply("ok", &st, &mut rng);
        assert!(matches!(r.act, Some(Act::Gaming | Act::Ball)));
    }

    #[test]
    fn animals_only_meow() {
        let mut t = Talker::new(Persona { name: "Mun".into(), user: "bạn".into(), me: "em".into(), personality: Personality::Lazy, animal: true, species: Species::Cat });
        let mut rng = Rng::new();
        for topic in [Topic::Hungry, Topic::Reunion, Topic::Intro, Topic::Joke] {
            let l = t.line(topic, &mut rng);
            let f = fold(&l);
            assert!(f.contains("me") || f.contains("mrr") || f.contains("purr"), "{l}");
        }
        assert!(t.reply("hello", &Status::default(), &mut rng).text.to_lowercase().contains("m"));
    }
}

#[cfg(test)]
mod demo {
    use super::*;

    /// Prints a sample conversation: `cargo test demo_dialogue -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn demo_dialogue() {
        let mut t = Talker::new(Persona { name: "Mi".into(), user: "chủ nhân".into(), me: "em".into(), personality: Personality::Clingy, animal: false, species: Species::Cat });
        let mut rng = Rng::new();
        let st = Status { hour: 21, minute: 30, day: 3, month: 12, weekday: 4, happy: true, ..Default::default() };
        for m in [
            "chào em", "em khỏe không", "huhu", "sếp mắng anh hôm nay", "cảm ơn em", ":D", "anh được thưởng tết", "tên tôi là Minh",
            "em thích gì", "kể chuyện cười đi", "thời tiết Hà Nội mai thế nào", "hôm nay anh đi siêu thị", "em có yêu anh không?",
            "em dễ thương quá", "T_T", "bố mẹ anh cãi nhau", "mệt quá", "em bao nhiêu tuổi?", "đố vui đi", "tôi là ai?", "đi ngủ đi em",
            "ngủ ngon nhé", "hic", "không có gì đâu", "giá vàng hôm nay", "chán quá", "hát đi", "bye",
        ] {
            let r = t.reply(m, &st, &mut rng);
            println!("> {m}\n  {}{}", r.text, r.search.map(|q| format!("   [mở web: {q}]")).unwrap_or_default());
        }
    }
}
