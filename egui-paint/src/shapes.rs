//! Реализации `Drawable`: прямоугольник, эллипс, линия, «карандаш».
//!
//! Каждая фигурка — маленький `struct` без наследования. Общий код
//! (цвет/толщина) лежит в поле `style`, а не в базовом классе —
//! композиция вместо наследования, «как в Rust принято».

use eframe::egui;
use egui::{vec2, Pos2, Rect, Shape, StrokeKind};

use crate::docfile::{style_to_data, ShapeData};
use crate::drawable::{dist_point_to_segment, hit_tolerance, stroke, Drawable, Style};
use crate::oneeuro::{OneEuro, Params};
use std::time::Instant;

// ---------------------------------------------------------------------------
// Отрезок
// ---------------------------------------------------------------------------

pub struct StraightLine {
    pub a: Pos2,
    pub b: Pos2,
    pub style: Style,
}

impl StraightLine {
    pub fn new(a: Pos2, style: Style) -> Self {
        Self { a, b: a, style }
    }
}

impl Drawable for StraightLine {
    fn draw(&self, painter: &egui::Painter) {
        painter.line_segment([self.a, self.b], stroke(&self.style));
    }

    fn drag_update(&mut self, to: Pos2) {
        self.b = to;
    }

    fn hit_test(&self, p: Pos2, tolerance: f32) -> bool {
        dist_point_to_segment(p, self.a, self.b) <= hit_tolerance(self.style.width) + tolerance
    }

    fn is_valid(&self) -> bool {
        (self.b - self.a).length() > 1.0
    }

    fn kind(&self) -> &'static str {
        "линия"
    }

    fn to_data(&self) -> ShapeData {
        ShapeData::Line { a: [self.a.x, self.a.y], b: [self.b.x, self.b.y], style: style_to_data(&self.style) }
    }
}

// ---------------------------------------------------------------------------
// Прямоугольник (храним два угла)
// ---------------------------------------------------------------------------

pub struct Rectangle {
    pub a: Pos2,
    pub b: Pos2,
    pub style: Style,
}

impl Rectangle {
    pub fn new(a: Pos2, style: Style) -> Self {
        Self { a, b: a, style }
    }

    fn rect(&self) -> Rect {
        Rect::from_two_pos(self.a, self.b)
    }
}

impl Drawable for Rectangle {
    fn draw(&self, painter: &egui::Painter) {
        let r = self.rect();
        if let Some(fill) = self.style.fill {
            painter.add(Shape::rect_filled(r, 0.0, fill));
        }
        painter.add(Shape::rect_stroke(r, 0.0, stroke(&self.style), StrokeKind::Inside));
    }

    fn drag_update(&mut self, to: Pos2) {
        self.b = to;
    }

    fn hit_test(&self, p: Pos2, tolerance: f32) -> bool {
        if self.style.fill.is_some() && self.rect().contains(p) {
            return true; // залитая фигура «нажимается» и внутри контура
        }
        // Попадание = точка в «рамке» шириной в штрих (+допуск):
        // внутри увеличенного прямоугольника, но не внутри уменьшенного.
        let pad = hit_tolerance(self.style.width) + tolerance;
        let outer = self.rect().expand(pad);
        let inner = self.rect().shrink(pad);
        outer.contains(p) && !inner.contains(p)
    }

    fn is_valid(&self) -> bool {
        let r = self.rect();
        r.width() > 1.0 && r.height() > 1.0
    }

    fn kind(&self) -> &'static str {
        "прямоугольник"
    }

    fn to_data(&self) -> ShapeData {
        ShapeData::Rectangle { a: [self.a.x, self.a.y], b: [self.b.x, self.b.y], style: style_to_data(&self.style) }
    }
}

// ---------------------------------------------------------------------------
// Эллипс (вписан в прямоугольник a—b)
// ---------------------------------------------------------------------------

pub struct Ellipse {
    pub a: Pos2,
    pub b: Pos2,
    pub style: Style,
}

impl Ellipse {
    pub fn new(a: Pos2, style: Style) -> Self {
        Self { a, b: a, style }
    }

    fn params(&self) -> (Pos2, egui::Vec2) {
        let r = Rect::from_two_pos(self.a, self.b);
        (r.center(), (r.size() * 0.5).max(vec2(0.5, 0.5)))
    }
}

impl Drawable for Ellipse {
    fn draw(&self, painter: &egui::Painter) {
        let (center, radii) = self.params();
        if let Some(fill) = self.style.fill {
            painter.add(Shape::ellipse_filled(center, radii, fill));
        }
        painter.add(Shape::ellipse_stroke(center, radii, stroke(&self.style)));
    }

    fn drag_update(&mut self, to: Pos2) {
        self.b = to;
    }

    fn hit_test(&self, p: Pos2, tolerance: f32) -> bool {
        // Залитый эллипс — кликабелен и внутри.
        let (center, radii) = self.params();
        if self.style.fill.is_some() {
            let dx = (p.x - center.x) / radii.x.max(f32::EPSILON);
            let dy = (p.y - center.y) / radii.y.max(f32::EPSILON);
            if dx * dx + dy * dy <= 1.0 {
                return true;
            }
        }
        // Контур «аппроксимируем» полилинией из 48 сегментов —
        // дёшево и для ластика достаточно точно.
        let tol = hit_tolerance(self.style.width) + tolerance;
        const N: usize = 48;
        let point = |i: usize| -> Pos2 {
            let t = std::f32::consts::TAU * (i as f32) / (N as f32);
            center + vec2(t.cos() * radii.x, t.sin() * radii.y)
        };
        for i in 0..N {
            if dist_point_to_segment(p, point(i), point((i + 1) % N)) <= tol {
                return true;
            }
        }
        false
    }

    fn is_valid(&self) -> bool {
        let r = Rect::from_two_pos(self.a, self.b);
        r.width() > 1.0 && r.height() > 1.0
    }

    fn kind(&self) -> &'static str {
        "эллипс"
    }

    fn to_data(&self) -> ShapeData {
        ShapeData::Ellipse { a: [self.a.x, self.a.y], b: [self.b.x, self.b.y], style: style_to_data(&self.style) }
    }
}

// ---------------------------------------------------------------------------
// Карандаш: ломаная из точек, собранных при перетаскивании
// ---------------------------------------------------------------------------

pub struct Pencil {
    pub points: Vec<Pos2>,
    pub style: Style,
    /// Онлайн-фильтр «на лету»: идёт в комплекте с черновиком, состояние
    /// живёт всю длину штриха и гибнет вместе с ним (новый штрих — чистый лист).
    filter: Option<OneEuro>,
    last_sample: Option<Instant>,
}

impl Pencil {
    /// `filter` — `Some`, если в настройках включён One Euro. Отключаемый
    /// фильтр — лучшее учебное пособие: одним чекбоксом включили/выключили
    /// и сразу видно, что он меняет.
    pub fn new(at: Pos2, style: Style, filter: Option<Params>) -> Self {
        Self {
            points: vec![at],
            style,
            filter: filter.map(OneEuro::new),
            last_sample: Some(Instant::now()),
        }
    }

    /// Сглаживание «гладкой ломаной»: квадратичные кривые Безье через
    /// середины соседних сегментов. Кривая проходит рядом с исходными
    /// точками и имеет непрерывность C1 в стыках — изломов нет даже на
    /// резких поворотах. Дёшево: одна оценка на точку сэмплирования.
    fn smoothed(&self) -> Vec<Pos2> {
        const SAMPLES: usize = 6;
        if self.points.len() < 3 {
            return self.points.clone();
        }
        let mid = |a: Pos2, b: Pos2| ((a.to_vec2() + b.to_vec2()) * 0.5).to_pos2();
        let quad = |a: Pos2, c: Pos2, b: Pos2, t: f32| -> Pos2 {
            let u = 1.0 - t;
            (a.to_vec2() * (u * u) + c.to_vec2() * (2.0 * u * t) + b.to_vec2() * (t * t)).to_pos2()
        };
        let mut out = vec![self.points[0], mid(self.points[0], self.points[1])];
        for w in self.points.windows(3) {
            let (a, c, b) = (mid(w[0], w[1]), w[1], mid(w[1], w[2]));
            for i in 1..=SAMPLES {
                out.push(quad(a, c, b, i as f32 / SAMPLES as f32));
            }
        }
        out.push(*self.points.last().unwrap());
        out
    }
}

impl Drawable for Pencil {
    fn draw(&self, painter: &egui::Painter) {
        // ВАЖНО: рисуем всю ломаную ОДНИМ Shape::Path(PathShape::line),
        // а не поотдельными line_segment. Тесселятор epaint штрихует
        // такую полилинию единым «перьевым» стрипом (feathered stroke):
        // стыки сегментов получают скруглённые соединения и концы, и на
        // большой толщине не появляется «заломов»-вырезов на поворотах.
        if self.points.len() < 2 {
            return;
        }
        let path = egui::epaint::PathShape::line(self.smoothed(), stroke(&self.style));
        painter.add(Shape::Path(path));
    }

    fn drag_update(&mut self, to: Pos2) {
        // One Euro подключается ровно здесь — в точке, где «сырой» мышиный
        // отсчёт превращается в точку документа. dt — реальное время между
        // событиями, фильтр работает во временной области, а не «на кадр».
        let now = Instant::now();
        let dt = self.last_sample.map_or(1.0 / 60.0, |t| now.duration_since(t).as_secs_f32());
        self.last_sample = Some(now);
        let to = match &mut self.filter {
            Some(f) => f.filter(to, dt),
            None => to,
        };

        // Не запоминаем каждую мышиную точку: достаточно точек раз в
        // 1.5 px — линии те же, памяти и тесселяции в разы меньше.
        if self.points.last().is_none_or(|last| (to - *last).length() > 1.5) {
            self.points.push(to);
        }
    }

    fn hit_test(&self, p: Pos2, tolerance: f32) -> bool {
        let tol = hit_tolerance(self.style.width) + tolerance;
        self.points.windows(2).any(|pair| dist_point_to_segment(p, pair[0], pair[1]) <= tol)
    }

    fn is_valid(&self) -> bool {
        self.points.len() >= 2
    }

    fn kind(&self) -> &'static str {
        "карандаш"
    }

    fn to_data(&self) -> ShapeData {
        ShapeData::Pencil {
            points: self.points.iter().map(|p| [p.x, p.y]).collect(),
            style: style_to_data(&self.style),
        }
    }
}
