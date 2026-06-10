pub mod image_loader;
pub mod pdf_loader;

use std::path::Path;
use eframe::egui;
use crate::state::ViewerContent;

// ─── Trait Strategy ────────────────────────────────────────────────────────────

pub trait FileLoader: Send + Sync {
    fn supported_extensions(&self) -> &[&str];

    fn load(&self, path: &Path, ctx: &egui::Context) -> Result<Box<dyn ViewerContent>, String>;

    /// Dérivé automatiquement — pas besoin de l'override dans les implémentations.
    fn can_load(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|ext| {
                let lower = ext.to_lowercase();
                self.supported_extensions().iter().any(|&s| s == lower.as_str())
            })
            .unwrap_or(false)
    }
}

// ─── Registry (Open/Closed) ────────────────────────────────────────────────────
// Pour supporter un nouveau format : ajouter un loader ici, nulle part ailleurs.

pub struct LoaderRegistry {
    loaders: Vec<Box<dyn FileLoader>>,
}

impl LoaderRegistry {
    pub fn new() -> Self {
        Self {
            loaders: vec![
                Box::new(image_loader::ImageLoader),
                Box::new(pdf_loader::PdfLoader),
            ],
        }
    }

    /// Trouve le bon loader et charge le fichier.
    pub fn load(&self, path: &Path, ctx: &egui::Context) -> Result<Box<dyn ViewerContent>, String> {
        self.loaders
            .iter()
            .find(|l| l.can_load(path))
            .ok_or_else(|| {
                let ext = path.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("?");
                format!("Format '.{ext}' non supporté")
            })?
            .load(path, ctx)
    }

    /// Filtres pour le FileDialog natif.
    pub fn dialog_extensions(&self) -> Vec<&str> {
        self.loaders
            .iter()
            .flat_map(|l| l.supported_extensions().iter().copied())
            .collect()
    }
}
