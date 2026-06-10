use eframe::egui;
use crate::ocr::TextLine;

pub trait ViewerContent {
    fn show(&mut self, ui: &mut egui::Ui);

    fn page_count(&self)             -> usize { 1 }
    fn current_page(&self)           -> usize { 0 }
    fn go_to_page(&mut self, _p: usize) {}

    // OCR — implémenté seulement par ImageContent
    fn supports_ocr(&self)           -> bool  { false }
    fn has_ocr_results(&self)        -> bool  { false }
    /// Extrait l'image brute pour l'envoyer au thread OCR (libère la mémoire ensuite)
    fn take_image_for_ocr(&mut self) -> Option<image::DynamicImage> { None }
    /// Reçoit les résultats depuis le thread OCR
    fn set_ocr_results(&mut self, _lines: Vec<TextLine>) {}
    fn toggle_ocr_overlay(&mut self) {}
}

pub enum AppState {
    Empty,
    Loaded { content: Box<dyn ViewerContent>, path: String },
    Error(String),
}

impl Default for AppState {
    fn default() -> Self { AppState::Empty }
}
