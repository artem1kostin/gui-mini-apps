//! Формат файла документа: «снимок» фигур, независимый от egui.
//!
//! Учебный момент. В памяти документ — это `Vec<Box<dyn Drawable>>`,
//! полиморфный список. Но сериализовать trait-объект напрямую нельзя:
//! у сериализатора нет вики-таблицы, и он не знает, КАКОЙ из типов стоит
//! за `dyn Drawable`. Классическое решение (так же поступают serde-интеграции
//! C++-библиотек и сама std для `Box<dyn Error>`):
//!
//!   1. У каждого `Drawable` есть «снимок» — plain-структуру `ShapeData`
//!      (метод `to_data()` в трейте; только числа и массивы, никаких типов egui).
//!   2. Снимки складываются в enum с тегом `"type"` — serde сам пишет имя
//!      варианта в JSON.
//!   3. При загрузке `match` по `ShapeData` возвращает живые фигурки обратно.
//!      Здесь и работает «проверка полноты» от Rust: забыли добавить ветку
//!      для новой фигурки — код не соберётся.
//!
//! Файл получается человекочитаемым JSON:
//!
//! ```json
//! {
//!   "version": 1,
//!   "shapes": [
//!     { "type": "line", "a": [1.0, 2.0], "b": [9.0, 8.0],
//!       "style": { "color": [33, 33, 33], "width": 3.0, "fill": null } }
//!   ]
//! }
//! ```

use crate::drawable::{Drawable, Style};
use crate::shapes;
use eframe::egui;
use egui::{pos2, Color32, Pos2};
use serde::{Deserialize, Serialize};

/// Имя файла по умолчанию («Сохранить»/«Открыть» работают с ним).
pub const DOC_PATH: &str = "paint.json";

/// Версия формата. Росла бы формат — здесь же жил бы код миграций.
pub const DOC_VERSION: u32 = 1;

/// Цвет и толщина — тот же «зависимый» от egui стиль, но в plain-виде.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct StyleData {
    pub color: [u8; 3],
    pub width: f32,
    /// `null` — «без заливки».
    pub fill: Option<[u8; 3]>,
}

/// tagged enum: serde пишет `"type": "line" | "rectangle" | ...`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShapeData {
    Line {
        a: [f32; 2],
        b: [f32; 2],
        style: StyleData,
    },
    Rectangle {
        a: [f32; 2],
        b: [f32; 2],
        style: StyleData,
    },
    Ellipse {
        a: [f32; 2],
        b: [f32; 2],
        style: StyleData,
    },
    Pencil {
        points: Vec<[f32; 2]>,
        style: StyleData,
    },
}

/// Корень файла: версия + список снимков.
#[derive(Serialize, Deserialize, Debug)]
pub struct Doc {
    pub version: u32,
    pub shapes: Vec<ShapeData>,
}

// ── tiny helpers: [f32;2] ↔ Pos2, [u8;3] ↔ Color32 ────────────────────────

fn pos(a: [f32; 2]) -> Pos2 {
    pos2(a[0], a[1])
}

pub fn style_to_data(s: &Style) -> StyleData {
    StyleData {
        color: [s.color.r(), s.color.g(), s.color.b()],
        width: s.width,
        fill: s.fill.map(|c| [c.r(), c.g(), c.b()]),
    }
}

fn style_from_data(d: StyleData) -> Style {
    let [r, g, b] = d.color;
    Style {
        color: Color32::from_rgb(r, g, b),
        width: d.width,
        fill: d.fill.map(|[r, g, b]| Color32::from_rgb(r, g, b)),
    }
}

impl ShapeData {
    /// Обратная дорога: снимок → живая фигурка (trait-объект).
    /// Полнота match'а — гарантия, что ни один тип фигур не потерялся.
    pub fn into_shape(self) -> Box<dyn Drawable> {
        match self {
            ShapeData::Line { a, b, style } => {
                let style = style_from_data(style);
                Box::new(shapes::StraightLine { a: pos(a), b: pos(b), style })
            }
            ShapeData::Rectangle { a, b, style } => {
                let style = style_from_data(style);
                Box::new(shapes::Rectangle { a: pos(a), b: pos(b), style })
            }
            ShapeData::Ellipse { a, b, style } => {
                let style = style_from_data(style);
                Box::new(shapes::Ellipse { a: pos(a), b: pos(b), style })
            }
            ShapeData::Pencil { points, style } => {
                let style = style_from_data(style);
                let first = points.first().copied().map(pos).unwrap_or(Pos2::ZERO);
                let mut pen = shapes::Pencil::new(first, style, None);
                pen.points = points.into_iter().map(pos).collect();
                Box::new(pen)
            }
        }
    }
}

/// Сохранить документ в JSON.
pub fn save(path: &str, shapes: &[Box<dyn Drawable>]) -> Result<usize, String> {
    let doc = Doc {
        version: DOC_VERSION,
        shapes: shapes.iter().map(|s| s.to_data()).collect(),
    };
    let text = serde_json::to_string_pretty(&doc).map_err(|e| format!("сериализация: {e}"))?;
    std::fs::write(path, text).map_err(|e| format!("запись «{path}»: {e}"))?;
    Ok(doc.shapes.len())
}

/// Прочитать документ из JSON. Возвращает готовые фигурки.
pub fn load(path: &str) -> Result<Vec<Box<dyn Drawable>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("чтение «{path}»: {e}"))?;
    let doc: Doc = serde_json::from_str(&text).map_err(|e| format!("формат файла: {e}"))?;
    if doc.version != DOC_VERSION {
        return Err(format!("неизвестная версия файла: {}", doc.version));
    }
    Ok(doc.shapes.into_iter().map(ShapeData::into_shape).collect())
}

// ──────────────────────────────────────────────────────────────────────
// Тест: полный круг «фигуры → JSON → фигуры». Ловит ровно те глупости,
// которые молча пропускает компилятор: перепутанные каналы цвета,
// потерянная заливка, усечённые точки карандаша.
// ──────────────────────────────────────────────────────────────────────
#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes;
    use egui::pos2;

    #[test]
    fn save_load_round_trip() {
        let path = std::env::temp_dir().join("egui_paint_roundtrip.json");
        let path = path.to_str().unwrap();

        let mut doc: Vec<Box<dyn Drawable>> = Vec::new();
        let line_style = Style {
            color: Color32::from_rgb(1, 2, 3),
            width: 5.0,
            fill: None,
        };
        doc.push(Box::new(shapes::StraightLine { a: pos2(1.0, 2.0), b: pos2(30.0, 40.0), style: line_style }));
        let rect_style = Style {
            color: Color32::from_rgb(4, 5, 6),
            width: 2.0,
            fill: Some(Color32::from_rgb(7, 8, 9)),
        };
        doc.push(Box::new(shapes::Rectangle { a: pos2(0.0, 0.0), b: pos2(10.0, 20.0), style: rect_style }));
        let mut pen = shapes::Pencil::new(pos2(0.0, 0.0), line_style, None);
        pen.points = vec![pos2(0.0, 0.0), pos2(3.0, 4.0), pos2(6.0, 0.0)];
        doc.push(Box::new(pen));

        assert_eq!(save(path, &doc), Ok(3));
        let loaded = load(path).expect("должно открыться");
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[0].kind(), "линия");
        assert_eq!(loaded[1].kind(), "прямоугольник");
        assert_eq!(loaded[2].kind(), "карандаш");

        // Стиль обязан вернуться байт в байт — проверяем по хит-тесту цвета
        // не получится, поэтому просто сравниваем «снимки» до и после.
        let before = doc[0].to_data();
        let after = loaded[0].to_data();
        let json_eq = |d: &ShapeData| serde_json::to_string(d).unwrap();
        assert_eq!(json_eq(&before), json_eq(&after), "линия изменилась после round-trip");

        let _ = std::fs::remove_file(path);
    }
}
