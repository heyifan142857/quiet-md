use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct Entry {
    pub id: String,
    /// The family name its files carry (what GPUI looks it up by).
    pub family: String,
    pub zh: String,
    pub en: String,
    #[serde(default)]
    pub group: Group,
    /// Where 设置's font list files it: hei, song, kai, yuan, mono, latin-serif, latin-sans.
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub trial: bool,
    pub files: Vec<File>,
}

#[derive(Deserialize, Debug, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Group { #[default] Cjk, Latin, Mono }

#[derive(Deserialize, Debug)]
pub struct File {
    pub name: String,
    pub sha256: String,
    pub size: u64,
    /// Stored deflated (Xiaolai).
    #[serde(default)]
    pub zlib: bool,
}

impl Entry {
    pub fn class(&self) -> crate::font_classes::Class {
        use crate::font_classes::Class;
        match self.class.as_str() { "hei" => Class::Hei, "song" => Class::Song, "kai" => Class::Kai, "yuan" => Class::Yuan, "mono" => Class::Mono, "latin-serif" => Class::LatinSerif, "latin-sans" => Class::LatinSans, _ => Class::Other }
    }
    pub fn size(&self) -> u64 { self.files.iter().map(|f| f.size).sum() }
    pub fn name(&self) -> &str { if matches!(crate::settings::lang(), crate::settings::Lang::Zh | crate::settings::Lang::ZhTw) { &self.zh } else { &self.en } }
}

pub fn catalog() -> &'static [Entry] { &[] }
pub fn entry(id: &str) -> Option<&'static Entry> { catalog().iter().find(|e| e.id == id) }

/// The catalog font a family name belongs to, ignoring case.
pub fn by_family(family: &str) -> Option<&'static Entry> {
    let family = family.trim();
    catalog().iter().find(|e| e.family.eq_ignore_ascii_case(family))
}

pub fn listed() -> impl Iterator<Item = &'static Entry> { catalog().iter() }

pub fn fonts(_: &str) -> Option<Vec<&'static [u8]>> { None }
pub fn registered(_: &str) -> bool { false }
pub fn pending(_: &str) -> bool { false }
pub fn on_disk(_: &str) -> bool { false }
pub fn progress(_: &str) -> f32 { 0. }
pub enum Mode {
    /// Only what the cache holds (a document font at launch: a missing one is
    /// offered again, not fetched behind the reader's back).
    Cache,
    /// The cache, else the download site, unless a recent attempt failed.
    Fetch,
    /// `Fetch` for something the user asked for: a recent failure doesn't hold it back.
    Now,
}

/// A font arrived (`ok`), or could not be had (`error`: a failed fetch;
/// None: not in the cache, `Mode::Cache`). `n` counts the events.
#[derive(Clone, Debug)]
pub struct Changed { pub id: String, pub ok: bool, pub error: Option<String>, pub n: u32 }
impl gpui::Global for Changed {}

/// Set every 250 ms while a font downloads (progress shown).
pub struct Tick;
impl gpui::Global for Tick {}

/// Get font `id`'s files unless they are here, on their way, or (`Fetch`) a
/// recent attempt failed. Main thread only (elsewhere a no-op).
pub fn want(_: &str, _: Mode) {}
pub fn register(_: &str, _: &gpui::TextSystem) -> bool { false }
pub fn delete(_: &str) -> std::io::Result<()> { Ok(()) }
