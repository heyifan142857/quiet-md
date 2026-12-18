//! Opaque compatibility payload for the DocxXML codec. Never opens a canvas.
pub const DEFAULT_HEIGHT: f32 = 360.;

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub height: f32,
    pub elements: Vec<serde_json::Value>,
    source: String,
}

impl Default for Board {
    fn default() -> Self { Self { height: DEFAULT_HEIGHT, elements: vec![], source: r#"{"elements":[],"files":{}}"#.into() } }
}

impl Board {
    pub fn from_scene(json: &str, height: f32) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(json).ok()?;
        Some(Self { height, elements: value.get("elements")?.as_array()?.clone(), source: json.into() })
    }

    pub fn scene_json(&self) -> String {
        if self.source.is_empty() { r#"{"elements":[],"files":{}}"#.into() } else { self.source.clone() }
    }

    pub fn plain_text(&self) -> String {
        self.elements.iter().filter_map(|e| e.get("text")?.as_str()).collect::<Vec<_>>().join("\n")
    }
}
