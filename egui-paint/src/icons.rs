//! Векторные пиктограммы инструментов для тулбара.
//!
//! Эмодзи-иконки оказались лотереей: на разных системах они либо
//! подменяются «тофу» (пустыми квадратами), либо рисуются так, что
//! инструмент не угадывается. Рисуем значки примитивами самого egui —
//! чётко, монохромно и одинаково везде, как в классическом MS Paint.

use crate::drawable::Tool;
use eframe::egui;
use egui::{vec2, Color32, Pos2, Rect, Shape, Stroke, StrokeKind};

/// Нарисовать значок инструмента `tool` по центру `rect` цветом `color`.
pub fn draw(painter: &egui::Painter, rect: Rect, tool: Tool, color: Color32) {
    let c = rect.center();
    let at = |dx: f32, dy: f32| -> Pos2 { c + vec2(dx, dy) };
    let seg = |a: Pos2, b: Pos2, w: f32| {
        painter.line_segment([a, b], Stroke::new(w, color));
    };

    match tool {
        Tool::Pencil => {
            // Карандаш: толстый корпус, заточенный клин, грифель, оправа.
            seg(at(-4.0, 4.0), at(6.0, -6.0), 5.0); // корпус
            painter.add(Shape::Path(egui::epaint::PathShape::convex_polygon(
                vec![at(-7.5, 7.5), at(-2.4, 7.2), at(-7.2, 2.4)],
                color,
                Stroke::NONE,
            )));
            painter.add(Shape::circle_filled(at(-6.9, 6.9), 1.1, color)); // грифель
            seg(at(4.2, -3.4), at(7.6, -6.8), 2.2); // оправа стёрки
        }
        Tool::Line => {
            // Отрезок с «ручками» на концах — именно то и рисует.
            seg(at(-9.0, 9.0), at(9.0, -9.0), 2.0);
            painter.add(Shape::circle_filled(at(-9.0, 9.0), 2.2, color));
            painter.add(Shape::circle_filled(at(9.0, -9.0), 2.2, color));
        }
        Tool::Rectangle => {
            painter.add(Shape::rect_stroke(
                Rect::from_center_size(c, vec2(21.0, 15.0)),
                0.0,
                Stroke::new(2.0_f32, color),
                StrokeKind::Inside,
            ));
        }
        Tool::Ellipse => {
            // Заметно вытянутый эллипс — не путать с точкой/кругом.
            painter.add(Shape::ellipse_stroke(
                c,
                vec2(10.0, 7.5),
                Stroke::new(2.0_f32, color),
            ));
        }
        Tool::Eraser => {
            // Классический «ластик-брусок» под наклоном + крошки.
            let ghost = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 60);
            let crumb = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 140);
            painter.add(Shape::Path(egui::epaint::PathShape::convex_polygon(
                vec![at(-9.0, 5.0), at(4.0, 5.0), at(9.0, -6.5), at(-4.0, -6.5)],
                ghost,
                Stroke::new(1.5_f32, color),
            )));
            seg(at(-9.0, 5.0), at(4.0, 5.0), 3.0); // резиновая грань
            painter.add(Shape::circle_filled(at(8.5, 7.5), 1.3, crumb)); // стёртое
            painter.add(Shape::circle_filled(at(11.5, 4.5), 1.0, crumb));
        }
    }
}
