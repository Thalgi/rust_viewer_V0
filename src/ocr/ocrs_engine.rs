use std::path::Path;
use image::DynamicImage;
use ocrs::{ImageSource, OcrEngine as OcrsLib, OcrEngineParams};
use rten::Model;
use rten_imageproc::RotatedRect;
use super::{OcrEngine, TextLine};

// ─── Moteur ────────────────────────────────────────────────────────────────────

pub struct OcrsEngine {
    engine: OcrsLib,
}

impl OcrsEngine {
    /// Charge les deux modèles rten depuis le disque.
    /// Appel unique au démarrage — modèles réutilisés ensuite.
    pub fn load(detection: &Path, recognition: &Path) -> Result<Self, String> {
        let det = Model::load_file(detection)
            .map_err(|e| format!("Modèle détection introuvable ({}) : {e}", detection.display()))?;
        let rec = Model::load_file(recognition)
            .map_err(|e| format!("Modèle reconnaissance introuvable ({}) : {e}", recognition.display()))?;

        let engine = OcrsLib::new(OcrEngineParams {
            detection_model:    Some(det),
            recognition_model:  Some(rec),
            ..Default::default()
        })
        .map_err(|e| format!("Initialisation OCR : {e}"))?;

        Ok(Self { engine })
    }
}

impl OcrEngine for OcrsEngine {
    fn detect_lines(&self, image: &DynamicImage) -> Result<Vec<TextLine>, String> {
        let rgb = image.to_rgb8();
        let (w, h) = rgb.dimensions();

        let source = ImageSource::from_bytes(rgb.as_raw(), (w, h))
            .map_err(|e| format!("Préparation image OCR : {e}"))?;

        let input = self.engine.prepare_input(source)
            .map_err(|e| format!("prepare_input : {e}"))?;

        // 1. Détecter les mots (bounding boxes)
        let words = self.engine.detect_words(&input)
            .map_err(|e| format!("detect_words : {e}"))?;

        // 2. Regrouper les mots en lignes
        let line_groups = self.engine.find_text_lines(&input, &words);

        // 3. Reconnaître le texte
        let line_texts = self.engine.recognize_text(&input, &line_groups)
            .map_err(|e| format!("recognize_text : {e}"))?;

        // 4. Construire les TextLine avec bounding box = union des mots de la ligne
        let lines = line_groups.iter()
            .zip(line_texts.iter())
            .filter_map(|(word_rects, text)| {
                let bbox = union_bbox(word_rects)?;
                let text = text.as_ref().map(|t| t.to_string()).unwrap_or_default();
                Some(TextLine { rect: bbox, text })
            })
            .collect();

        Ok(lines)
    }
}

// ─── Helpers ───────────────────────────────────────────────────────────────────

/// Calcule le rectangle englobant d'un groupe de RotatedRect (= une ligne)
fn union_bbox(rects: &[RotatedRect]) -> Option<[f32; 4]> {
    if rects.is_empty() { return None; }

    // corners() retourne [Vec2; 4] — Vec2 a .x et .y (glam::Vec2)
    let all_corners: Vec<_> = rects.iter().flat_map(|r| r.corners()).collect();

    let min_x = all_corners.iter().map(|c| c.x).fold(f32::INFINITY,     f32::min);
    let min_y = all_corners.iter().map(|c| c.y).fold(f32::INFINITY,     f32::min);
    let max_x = all_corners.iter().map(|c| c.x).fold(f32::NEG_INFINITY, f32::max);
    let max_y = all_corners.iter().map(|c| c.y).fold(f32::NEG_INFINITY, f32::max);

    Some([min_x, min_y, max_x - min_x, max_y - min_y])
}
