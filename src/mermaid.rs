use gpui::*;
use std::sync::Arc;
pub const LANG: &str = "Mermaid";
#[derive(Clone)]
pub struct Diagram {
    pub image: Arc<Image>,
    pub size: (f32, f32),
    /// The web: `image` as the browser drew it (`browser::raster`).
    #[cfg(target_family = "wasm")]
    pub raster: Option<Arc<RenderImage>>,
}

impl Diagram {
    /// What `img()` shows.
    pub fn source(&self) -> ImageSource {
        #[cfg(target_family = "wasm")]
        if let Some(r) = &self.raster { return ImageSource::Render(r.clone()); }
        ImageSource::Image(self.image.clone())
    }
}
