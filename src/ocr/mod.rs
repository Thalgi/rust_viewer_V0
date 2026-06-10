pub mod ocrs_engine;

use image::DynamicImage;

// ─── Résultat OCR ──────────────────────────────────────────────────────────────

/// Une ligne de texte détectée, en coordonnées pixels image
pub struct TextLine {
    pub rect: [f32; 4],   // [x, y, largeur, hauteur] — coordonnées pixels image
    #[allow(dead_code)]   // conservé pour affichage futur (export, search…)
    pub text: String,
}

// ─── Trait Strategy ────────────────────────────────────────────────────────────
// Permet de remplacer ocrs par un autre moteur sans toucher au reste.

pub trait OcrEngine: Send + Sync {
    fn detect_lines(&self, image: &DynamicImage) -> Result<Vec<TextLine>, String>;
}
