//! Мини-Paint на Rust + egui (eframe) — учебный пример.
//!
//! Все фигуры хранятся в одном списке `Vec<Box<dyn Drawable>>` —
//! это «аналог полиморфизма»: вызов `shape.draw(...)` для каждого
//! элемента списка попадает в свою реализацию (динамическая
//! диспетчеризация через vtable, как `virtual` в C++).
//!
//! Запуск:  `cargo run --release`
//! Горячие клавиши: P/L/R/E/X — инструменты, Ctrl+Z / Ctrl+Y —
//! отмена/повтор, Ctrl+N / Ctrl+O / Ctrl+S — файл, Delete — очистить.

use eframe::egui;

mod docfile;
mod drawable;
mod icons;
mod oneeuro;
mod shapes;

use drawable::{Drawable, Style, Tool};
use egui::{vec2, Color32, CursorIcon, Key, Rect, Response, Sense, StrokeKind, Ui};
use std::time::Instant;

/// Цвета кнопок быстрой палитры.
const PALETTE: [[u8; 3]; 9] = [
    [33, 33, 33],
    [229, 57, 53],
    [251, 140, 0],
    [253, 216, 53],
    [67, 160, 71],
    [30, 136, 229],
    [142, 36, 170],
    [109, 76, 65],
    [255, 255, 255],
];

pub struct PaintApp {
    /// «Документ»: список фигур. Порядок = порядок рисования (Z-order).
    shapes: Vec<Box<dyn Drawable>>,
    /// Фигуры, снятые Ctrl+Z, чтобы вернуть их обратно.
    redo_stack: Vec<Box<dyn Drawable>>,
    /// Фигура, которую рисуем прямо сейчас (зажата кнопка мыши).
    draft: Option<Box<dyn Drawable>>,

    tool: Tool,
    brush: Style,
    /// Цвет абриса и заливки — как два «пера» CorelDRAW: [u8;3] удобнее
    /// отдавать колор-пикеру, а Option-состояние залики живёт в `fill_on`.
    stroke_rgb: [u8; 3],
    fill_rgb: [u8; 3],
    fill_on: bool,

    /// Настройки рисования (меню «Настройки»). Params лежит отдельной
    /// структурой, чтобы его можно было целиком передать новому карандашу.
    one_euro_on: bool,
    oe_params: oneeuro::Params,

    /// Последнее сообщение «файловых» операций — светится в статус-баре.
    status_note: Option<String>,

    dark: bool,
    fps: f32,
    t_frame: Instant,
}

impl Default for PaintApp {
    fn default() -> Self {
        Self {
            shapes: Vec::new(),
            redo_stack: Vec::new(),
            draft: None,
            tool: Tool::Pencil,
            brush: Style::default(),
            stroke_rgb: PALETTE[0],
            fill_rgb: PALETTE[4],
            fill_on: false,
            one_euro_on: true,
            oe_params: oneeuro::Params::default(),
            status_note: None,
            dark: true,
            fps: 0.0,
            t_frame: Instant::now(),
        }
    }
}

impl PaintApp {
    /// Пересобрать «кисть» из отдельных переключателей цвета/заливки.
    fn sync_brush(&mut self) {
        let [r, g, b] = self.stroke_rgb;
        self.brush.color = Color32::from_rgb(r, g, b);
        self.brush.fill = self.fill_on.then(|| {
            let [r, g, b] = self.fill_rgb;
            Color32::from_rgb(r, g, b)
        });
    }

    fn set_stroke(&mut self, rgb: [u8; 3]) {
        self.stroke_rgb = rgb;
        self.sync_brush();
    }

    fn set_fill(&mut self, rgb: [u8; 3]) {
        self.fill_rgb = rgb;
        self.fill_on = true;
        self.sync_brush();
    }

    fn set_no_fill(&mut self) {
        self.fill_on = false;
        self.sync_brush();
    }

    /// «Разрешение» на One Euro для нового штриха: `Some` — ставить фильтр.
    /// Отключается одной галочкой в ⚙ — сравнение «до/после» в два клика.
    fn filter_params(&self) -> Option<oneeuro::Params> {
        self.one_euro_on.then_some(self.oe_params)
    }

    fn undo(&mut self) {
        if let Some(shape) = self.shapes.pop() {
            self.redo_stack.push(shape);
        }
    }

    fn redo(&mut self) {
        if let Some(shape) = self.redo_stack.pop() {
            self.shapes.push(shape);
        }
    }

    fn clear_all(&mut self) {
        self.shapes.clear();
        self.redo_stack.clear();
    }

    fn set_note(&mut self, text: String) {
        self.status_note = Some(text);
    }

    fn new_doc(&mut self) {
        self.clear_all();
        self.set_note("Новый документ (не забудьте «Сохранить», если жалко)".to_owned());
    }

    /// «Сохранить»: сериализует полиморфный список через snapshots (docfile).
    fn save_doc(&mut self) {
        match docfile::save(docfile::DOC_PATH, &self.shapes) {
            Ok(n) => self.set_note(format!("Сохранено фигур: {n} → {}", docfile::DOC_PATH)),
            Err(e) => self.set_note(format!("Ошибка сохранения: {e}")),
        }
    }

    /// «Открыть»: загрузка полностью обращена сохранению — match по тегам
    /// собирает живые `Box<dyn Drawable>` обратно, приложение их не «знает».
    fn load_doc(&mut self) {
        match docfile::load(docfile::DOC_PATH) {
            Ok(shapes) => {
                let n = shapes.len();
                self.shapes = shapes;
                self.redo_stack.clear();
                self.draft = None;
                self.set_note(format!("Открыто фигур: {n} ← {}", docfile::DOC_PATH));
            }
            Err(e) => self.set_note(format!("Не удалось открыть: {e}")),
        }
    }

    /// Ластик: удалить верхнюю (последнюю нарисованную) фигуру под курсором.
    /// Именно «верхнюю» — идём с конца списка, как настоящие paint-программы.
    fn erase_at(&mut self, p: egui::Pos2) {
        if let Some(i) = self.shapes.iter().rposition(|s| s.hit_test(p, 0.0)) {
            self.shapes.remove(i);
            self.redo_stack.clear(); // удаление не отменяемо — упрощение, см. README
        }
    }

    /// Узкий тулбар в духе MS Paint: крупные пиктограммы без подписей,
    /// названия и горячие клавиши — во всплывающих подсказках.
    fn tools_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tools").resizable(false).exact_width(88.0).show(ctx, |ui| {
            // Один центральный поток — всё по центру, как в Paint'е.
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.add_space(4.0);

                // Инструменты: векторные значки, тултип = имя + клавиша.
                for tool in Tool::ALL {
                    let response = Self::icon_button(ui, self.tool == tool, tool);
                    let tooltip = format!("{} ({})", tool.label(), tool.shortcut());
                    if response.on_hover_text(tooltip).clicked() {
                        self.tool = tool;
                    }
                }

                ui.separator();

                self.color_block(ui);

                // Палитра быстрых цветов: ЛКМ — заливка, ПКМ — абрис,
                // как «перо» и «заливка» в CorelDRAW.
                for preset in PALETTE {
                    let response = ui.add(
                        egui::Button::new("")
                            .fill(Color32::from_rgb(preset[0], preset[1], preset[2]))
                            .min_size(vec2(52.0, 14.0))
                            .stroke(egui::Stroke::new(1.0_f32, Color32::from_gray(100))),
                    );
                    let tooltip = format!(
                        "#{:02X}{:02X}{:02X}\nЛКМ — заливка, ПКМ — абрис",
                        preset[0], preset[1], preset[2]
                    );
                    let response = response.on_hover_text(tooltip);
                    if response.clicked() {
                        self.set_fill(preset);
                    }
                    if response.secondary_clicked() {
                        self.set_stroke(preset);
                    }
                }

                ui.separator();

                // Толщина — вертикальный слайдер; колесо мыши на холсте тоже.
                let slider = egui::Slider::new(&mut self.brush.width, 1.0_f32..=64.0_f32)
                    .text("")
                    .vertical();
                ui.add(slider)
                    .on_hover_text("Толщина кисти\n…или колесо мыши на холсте");
            });
        });
    }

    /// Квадратная кнопка «подложка + векторная пиктограмма инструмента».
    fn icon_button(ui: &mut Ui, selected: bool, tool: Tool) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(56.0, 46.0), Sense::click());
        if ui.is_rect_visible(rect) {
            let visuals = ui.visuals();
            let painter = ui.painter();
            let bg = rect.shrink(3.0);
            if selected {
                painter.rect_filled(bg, 8.0, visuals.selection.bg_fill);
                painter.rect_stroke(bg, 8.0, visuals.selection.stroke, StrokeKind::Inside);
            } else if response.hovered() {
                painter.rect_filled(bg, 8.0, visuals.widgets.hovered.weak_bg_fill);
            }
            let fg = if selected { visuals.selection.stroke.color } else { visuals.text_color() };
            icons::draw(painter, rect, tool, fg);
        }
        response
    }

    /// «Заливка / абрис» в духе CorelDRAW: два квадрата внахлёст.
    /// Клик по каждому — всплывающая палитра; у «заливки» там же есть
    /// переключатель «без заливки» (квадрат тогда перечёркивается).
    fn color_block(&mut self, ui: &mut Ui) {
        let (area, _) = ui.allocate_exact_size(vec2(56.0, 46.0), Sense::hover());
        let fill_sq = Rect::from_min_size(area.min + vec2(8.0, 2.0), vec2(25.0, 25.0));
        let stroke_sq = Rect::from_min_size(area.min + vec2(23.0, 17.0), vec2(25.0, 25.0));

        let fill_color = if self.fill_on {
            Color32::from_rgb(self.fill_rgb[0], self.fill_rgb[1], self.fill_rgb[2])
        } else {
            Color32::WHITE
        };
        let stroke_color =
            Color32::from_rgb(self.stroke_rgb[0], self.stroke_rgb[1], self.stroke_rgb[2]);
        let frame = egui::Stroke::new(1.0_f32, Color32::from_gray(if self.dark { 130 } else { 150 }));

        let painter = ui.painter();
        // Заливка (левый квадрат, под абрисом).
        painter.rect_filled(fill_sq, 3.0, fill_color);
        if !self.fill_on {
            painter.line_segment(
                [fill_sq.left_top(), fill_sq.right_bottom()],
                egui::Stroke::new(1.5_f32, Color32::from_rgb(210, 70, 70)),
            );
        }
        painter.rect_stroke(fill_sq, 3.0, frame, StrokeKind::Inside);
        // Абрис (правый квадрат, поверх): белое «тело» с толстой каймой пера.
        painter.rect_filled(stroke_sq, 3.0, Color32::WHITE);
        painter.rect_stroke(stroke_sq, 3.0, egui::Stroke::new(5.0_f32, stroke_color), StrokeKind::Inside);
        painter.rect_stroke(stroke_sq, 3.0, frame, StrokeKind::Inside);

        // Кликабельные области поверх нарисованных квадратов.
        let fill_response = ui.interact(fill_sq.expand(2.0), ui.id().with("fill-sq"), Sense::click());
        let stroke_response =
            ui.interact(stroke_sq.expand(2.0), ui.id().with("stroke-sq"), Sense::click());

        let hover = egui::Stroke::new(1.5_f32, ui.visuals().strong_text_color());
        if fill_response.hovered() {
            painter.rect_stroke(fill_sq.expand(2.0), 4.0, hover, StrokeKind::Inside);
        }
        if stroke_response.hovered() {
            painter.rect_stroke(stroke_sq.expand(2.0), 4.0, hover, StrokeKind::Inside);
        }

        // Тултипы и попапы с выбором цвета. Внутри — встроенный 2D-пикер
        // (не вложенный попап, который закрывался бы кликом «вне» меню).
        let _ = egui::Popup::menu(&fill_response.on_hover_text("Цвет заливки…")).width(180.0)
            .show(|ui| {
                ui.label("Заливка");
                let mut hsva =
                    egui::epaint::Hsva::from(Color32::from_rgb(self.fill_rgb[0], self.fill_rgb[1], self.fill_rgb[2]));
                if egui::color_picker::color_picker_hsva_2d(ui, &mut hsva, egui::color_picker::Alpha::Opaque) {
                    let c = Color32::from(hsva);
                    self.set_fill([c.r(), c.g(), c.b()]);
                }
                if ui.button("✕ Без заливки").clicked() {
                    self.set_no_fill();
                }
            });

        let _ = egui::Popup::menu(&stroke_response.on_hover_text("Цвет абриса…")).width(180.0)
            .show(|ui| {
                ui.label("Абрис (контур)");
                let mut hsva = egui::epaint::Hsva::from(
                    Color32::from_rgb(self.stroke_rgb[0], self.stroke_rgb[1], self.stroke_rgb[2]),
                );
                if egui::color_picker::color_picker_hsva_2d(ui, &mut hsva, egui::color_picker::Alpha::Opaque) {
                    let c = Color32::from(hsva);
                    self.set_stroke([c.r(), c.g(), c.b()]);
                }
            });
    }

    /// Пункт меню: название + справа приглушённый хоткей; `enabled = false`
    /// делает пункт серым (как «Отменить», когда отменять нечего).
    fn menu_item(ui: &mut Ui, text: &str, shortcut: &str, enabled: bool) -> Response {
        let button = egui::Button::new(text)
            .shortcut_text(shortcut)
            .min_size(vec2(190.0, 0.0));
        ui.add_enabled(enabled, button)
    }

    /// Строка меню: Файл / Правка / Вид / Настройки. В egui нет «менюбара»
    /// из коробки — и это отличная демонстрация immediate mode: меню
    /// открывается прямо здесь, в текущем кадре, без единого колбэка.
    fn menu_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menubar").exact_height(28.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("Файл", |ui| {
                    ui.set_width(200.0);
                    if Self::menu_item(ui, "Создать", "Ctrl+N", true).clicked() {
                        self.new_doc();
                        ui.close();
                    }
                    if Self::menu_item(ui, "Открыть…", "Ctrl+O", true).clicked() {
                        self.load_doc();
                        ui.close();
                    }
                    if Self::menu_item(ui, "Сохранить", "Ctrl+S", true).clicked() {
                        self.save_doc();
                        ui.close();
                    }
                    ui.separator();
                    if Self::menu_item(ui, "Выход", "", true).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("Правка", |ui| {
                    ui.set_width(200.0);
                    if Self::menu_item(ui, "Отменить", "Ctrl+Z", !self.shapes.is_empty()).clicked() {
                        self.undo();
                        ui.close();
                    }
                    if Self::menu_item(ui, "Повторить", "Ctrl+Y", !self.redo_stack.is_empty()).clicked() {
                        self.redo();
                        ui.close();
                    }
                    ui.separator();
                    if Self::menu_item(ui, "Очистить холст", "Delete", !self.shapes.is_empty()).clicked() {
                        self.clear_all();
                        ui.close();
                    }
                });

                ui.menu_button("Вид", |ui| {
                    ui.set_width(200.0);
                    let item = egui::Button::new(if self.dark { "Светлая тема" } else { "Тёмная тема" })
                        .shortcut_text(if self.dark { "☀" } else { "🌙" })
                        .min_size(vec2(190.0, 0.0));
                    if ui.add(item).clicked() {
                        self.dark = !self.dark;
                        ui.close();
                    }
                });

                // Командные настройки живут своим меню — содержимое
                // перебралось из прежнего окна настроек без изменений.
                ui.menu_button("Настройки", |ui| {
                    ui.set_width(260.0);
                    ui.checkbox(&mut self.one_euro_on, "One Euro фильтр").on_hover_text(
                        "Адаптивное сглаживание дрожания руки (Casiez et al., CHI 2012):\n\
                         в покое сглаживает сильно, на быстром движении не лагает.\n\
                         Математика и тесты — в src/oneeuro.rs.",
                    );
                    ui.add_enabled_ui(self.one_euro_on, |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.oe_params.min_cutoff, 0.5_f32..=5.0_f32)
                                .text("min cutoff, Гц"),
                        )
                        .on_hover_text(
                            "Частота среза в покое: ниже — дрожь гасится сильнее,\n\
                             выше — заметнее «пластелиновый» шлейф за курсором.",
                        );
                        ui.add(
                            egui::Slider::new(&mut self.oe_params.beta, 0.0_f32..=0.2_f32)
                                .text("β — реакция на скорость"),
                        )
                        .on_hover_text(
                            "Насколько быстро фильтр «сдаётся» при разгоне руки\n\
                             и перестаёт тормозить сигнал. β = 0 — обычный постоянный LP.",
                        );
                    });
                    ui.separator();
                    ui.label(egui::RichText::new(
                        "Новые значения применяются к следующим штрихам\n\
                         (фильтр — состояние одного штриха, см. Pencil).",
                    )
                    .weak());
                });
            });
        });
    }

    /// Нижняя строка состояния.
    fn status_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Фигур: {}", self.shapes.len()));
                ui.separator();
                ui.label(format!("Инструмент: {}", self.tool.label()));
                ui.separator();
                let [sr, sg, sb] = self.stroke_rgb;
                ui.label(format!("Абрис: #{sr:02X}{sg:02X}{sb:02X}"));
                ui.separator();
                ui.label(if self.fill_on {
                    let [fr, fg, fb] = self.fill_rgb;
                    format!("Заливка: #{fr:02X}{fg:02X}{fb:02X}")
                } else {
                    "Заливка: нет".to_owned()
                });
                if let Some(draft) = &self.draft {
                    ui.separator();
                    ui.label(format!("рисуем {}…", draft.kind()));
                }
                ui.separator();
                ui.label(format!("К стеку отмены: {}", self.redo_stack.len()));
                if let Some(note) = &self.status_note {
                    ui.separator();
                    ui.label(egui::RichText::new(note).italics());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let fps = self.fps;
                    ui.label(
                        egui::RichText::new(format!("{fps:5.0} FPS"))
                            .monospace()
                            .color(if fps > 50.0 {
                                Color32::from_rgb(80, 200, 120)
                            } else {
                                Color32::from_rgb(230, 160, 60)
                            }),
                    );
                });
            });
        });
    }
}

impl eframe::App for PaintApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_brush();

        // ——— FPS: по реальным интервалам между кадрами (EMA-сглаживание) ———
        let dt = self.t_frame.elapsed().as_secs_f32().max(f32::EPSILON);
        self.t_frame = Instant::now();
        self.fps = self.fps.mul_add(0.9, (1.0 / dt) * 0.1);

        // ——— тема оформления ———
        ctx.set_visuals(if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() });

        // ——— горячие клавиши ———
        // egui immediate mode: не нужно ни на что «подписываться» —
        // просто каждый кадр читаем состояние ввода.
        let text_is_focused = ctx.memory(|m| m.focused().is_some());
        let (new_tool, undo, redo, clear, do_new, do_open, do_save) = ctx.input(|i| {
            if text_is_focused {
                return (None, false, false, false, false, false, false); // не мешаем вводу текста в пикере
            }
            let cmd = i.modifiers.command;
            let undo = cmd && i.key_pressed(Key::Z) && !i.modifiers.shift;
            let redo = cmd && (i.key_pressed(Key::Y) || (i.key_pressed(Key::Z) && i.modifiers.shift));
            let clear = i.key_pressed(Key::Delete);
            let do_new = cmd && i.key_pressed(Key::N);
            let do_open = cmd && i.key_pressed(Key::O);
            let do_save = cmd && i.key_pressed(Key::S);
            let tool = Tool::ALL
                .into_iter()
                .find(|t| {
                    let key = match t {
                        Tool::Pencil => Key::P,
                        Tool::Line => Key::L,
                        Tool::Rectangle => Key::R,
                        Tool::Ellipse => Key::E,
                        Tool::Eraser => Key::X,
                    };
                    i.key_pressed(key)
                });
            (tool, undo, redo, clear, do_new, do_open, do_save)
        });
        if let Some(tool) = new_tool {
            self.tool = tool;
        }
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if clear {
            self.clear_all();
        }
        if do_new {
            self.new_doc();
        }
        if do_open {
            self.load_doc();
        }
        if do_save {
            self.save_doc();
        }

        self.menu_bar(ctx);
        self.tools_panel(ctx);
        self.status_bar(ctx);

        // ——— главный холст ———
        egui::CentralPanel::default().show(ctx, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());

            // 1) Состояние мыши → меняем документ. В immediate mode
            //    нет никаких «слушателей»: мы сами смотрим, что делал
            //    курсор с этим прямоугольником за последнюю пару кадров.
            if response.hovered() {
                let dy = ui.input(|i| i.raw_scroll_delta).y;
                if dy != 0.0 {
                    self.brush.width = (self.brush.width + dy * 0.25).clamp(1.0, 64.0);
                }
            }
            if let Some(p) = response.interact_pointer_pos() {
                if response.drag_started() {
                    if self.tool == Tool::Eraser {
                        self.erase_at(p);
                    } else {
                        self.draft = self.tool.new_draft(p, self.brush, self.filter_params());
                    }
                }
                if response.dragged() {
                    match self.tool {
                        Tool::Eraser => self.erase_at(p),
                        _ => {
                            if let Some(draft) = &mut self.draft {
                                draft.drag_update(p);
                            }
                        }
                    }
                }
                if response.drag_stopped() {
                    if let Some(draft) = self.draft.take() {
                        if draft.is_valid() {
                            self.shapes.push(draft);
                            self.redo_stack.clear();
                        }
                    }
                }
            }

            // 2) Рисуем документ поверх белой «бумаги». Каждый кадр —
            //    заново весь список. Никакого «перерисовать только
            //    изменившуюся область»: см. README, почему это не страшно.
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, Color32::WHITE);
            for shape in &self.shapes {
                shape.draw(&painter);
            }
            if let Some(draft) = &self.draft {
                draft.draw(&painter);
            }

            response.on_hover_cursor(CursorIcon::Crosshair);
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1160.0, 800.0]) // ~+14% к 1024×700 — чтобы тулбар целиком влезал
            .with_min_inner_size([680.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Мини-Paint — Rust + egui",
        options,
        Box::new(|_cc| Ok(Box::new(PaintApp::default()))),
    )
}
