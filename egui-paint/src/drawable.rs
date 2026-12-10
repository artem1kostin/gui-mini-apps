//! «Интерфейс» Drawable и инструменты «кисти».
//!
//! В Rust нет классов и virtual-методов из C++, но есть трейты и
//! trait-объекты. Трейт `Drawable` — это «расширение» C++-интерфейса:
//!
//! ```cpp
//! // C++-эквивалент:
//! struct Drawable {
//!     virtual ~Drawable() = default;
//!     virtual void draw(const egui::Painter&) const = 0;
//!     virtual void drag_update(Pos2 to) = 0;
//!     virtual bool hit_test(Pos2 p, float tol) const = 0;
//! };
//! std::vector<std::unique_ptr<Drawable>> shapes;   // «список фигурок»
//! ```
//!
//! В Rust то же самое записывается как `Vec<Box<dyn Drawable>>`:
//! каждый элемент списка хранит указатель на «vtable» — вызов
//! `shape.draw(...)` — это динамическая диспетчеризация, ровно как
//! виртуальный вызов в C++. За это Rust не платит сборщиком мусора:
//! `Box` — единственное владеющее указание на память.

use eframe::egui;
use egui::{Color32, Pos2, Stroke};

/// Общие параметры любой фигуры — «стиль кисти».
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Цвет абриса (контура).
    pub color: Color32,
    pub width: f32,
    /// Цвет заливки; `None` — «без заливки», как ⃠ в CorelDRAW.
    pub fill: Option<Color32>,
}

impl Default for Style {
    fn default() -> Self {
        Self { color: Color32::BLACK, width: 3.0, fill: None }
    }
}

/// «Интерфейс рисуемого объекта». Любая новая фигурка (звёздочка,
/// текст, кривая Безье…) — это отдельный `struct` в `shapes.rs`,
/// реализующий этот трейт. Приложение о новых фигурках ничего не
/// знает и переписывать его не нужно — в этом и суть полиморфизма.
pub trait Drawable {
    /// Нарисовать себя на канвасе (в C++ — `const`-метод).
    fn draw(&self, painter: &egui::Painter);

    /// Продолжить рисование при перетаскивании мыши (второй угол,
    /// следующая точка «карандаша» и т. п.).
    fn drag_update(&mut self, to: Pos2);

    /// Трафаретный тест: попал ли клик в точку `p` (с допуском в
    /// `tolerance` точек). Нужен ластику.
    fn hit_test(&self, p: Pos2, tolerance: f32) -> bool;

    /// Готова ли фигура, чтобы добавить её в документ.
    /// (Например, «карандаш» из одной точки — не рисунок.)
    fn is_valid(&self) -> bool;

    /// Человекочитаемое имя — выводим в строке состояния.
    fn kind(&self) -> &'static str;

    /// «Снимок» фигуры для сохранения в файл. Trait-объекты не сериализуются
    /// напрямую (см. docfile.rs), поэтому каждый Drawable умеет превращаться
    /// в plain-структуру `ShapeData`, а сборкой JSON занимается enum с тегом.
    fn to_data(&self) -> crate::docfile::ShapeData;
}

/// Инструменты: то, ЧЕМ мы рисуем.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Pencil,
    Line,
    Rectangle,
    Ellipse,
    Eraser,
}

impl Tool {
    pub const ALL: [Tool; 5] = [
        Tool::Pencil,
        Tool::Line,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Eraser,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Tool::Pencil => "✏️ Карандаш",
            Tool::Line => "📏 Линия",
            Tool::Rectangle => "⬛ Прямоугольник",
            Tool::Ellipse => "⚪ Эллипс",
            Tool::Eraser => "🧹 Ластик",
        }
    }

    pub fn shortcut(&self) -> &'static str {
        match self {
            Tool::Pencil => "P",
            Tool::Line => "L",
            Tool::Rectangle => "R",
            Tool::Ellipse => "E",
            Tool::Eraser => "X",
        }
    }

    /// Начать «черновик» фигуры под курсором. Для ластика — None.
    /// Здесь и спрятана вся «фабрика» фигурок: возвращает trait-объект.
    /// `filter` — параметры One Euro (если включены в настройках), нужны
    /// только карандашу; остальные фигуры их честно игнорируют.
    pub fn new_draft(&self, at: Pos2, style: Style, filter: Option<crate::oneeuro::Params>) -> Option<Box<dyn Drawable>> {
        use crate::shapes;
        let draft: Box<dyn Drawable> = match self {
            Tool::Pencil => Box::new(shapes::Pencil::new(at, style, filter)),
            Tool::Line => Box::new(shapes::StraightLine::new(at, style)),
            Tool::Rectangle => Box::new(shapes::Rectangle::new(at, style)),
            Tool::Ellipse => Box::new(shapes::Ellipse::new(at, style)),
            Tool::Eraser => return None,
        };
        Some(draft)
    }
}

/// Расстояние от точки `p` до отрезка `a—b`. Пригодилось ластику
/// и хит-тестам «тонких» фигурок.
pub fn dist_point_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let denom = ab.length_sq().max(f32::EPSILON);
    let t = (p - a).dot(ab) / denom;
    let t = t.clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

/// Кисть с учётом толщины: допуск попадания = половина толщины + запас.
pub fn hit_tolerance(style_width: f32) -> f32 {
    style_width * 0.5 + 4.0
}

/// Вспомогательный конструктор штриха (в egui 0.33 `Stroke::new(толщина, цвет)`).
pub fn stroke(style: &Style) -> Stroke {
    Stroke::new(style.width, style.color)
}
