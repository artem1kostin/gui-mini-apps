"""mc.py — учебный двухпанельный файловый менеджер в духе Midnight Commander.

Учебный проект: показывает, как на Python + Textual строится TUI-приложение —
виджеты, фокус, сообщения, модальные экраны, «горячие» клавиши и CSS-стили.

Запуск:
    python mc.py [левая_папка] [правая_папка]

Управление (подробности в README.md):
    Tab        переключить активную панель
    Enter      открыть каталог / показать файл
    Backspace  на уровень вверх
    F3         просмотр файла
    F5         копировать в каталог другой панели
    F6         переместить / переименовать
    F7         создать каталог
    F8         удалить
    F10        выход
"""

from __future__ import annotations

import os
import shutil
import sys
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

from textual import work
from textual.app import App, Binding, ComposeResult
from textual.containers import Container, Horizontal, Vertical
from textual.message import Message
from textual.screen import ModalScreen
from textual.theme import Theme
from textual.widgets import Footer, Header, Input, Label, ListView, ListItem, Static

MAX_VIEW_BYTES = 200_000  # сколько байт файла показываем в просмотре


# ---------------------------------------------------------------------------
# Файловые данные
# ---------------------------------------------------------------------------

@dataclass
class Entry:
    """Один элемент списка: файл, каталог или «..»."""

    name: str
    path: Path
    is_dir: bool
    size: int | None
    mtime: float | None

    @property
    def display(self) -> str:
        return self.name + ("/" if self.is_dir else "")


def scan_dir(path: Path) -> list[Entry]:
    """Список содержимого каталога: «..», затем каталоги, затем файлы."""
    entries: list[Entry] = []
    parent = path.parent
    if parent != path:  # не для корня «/»
        entries.append(Entry("..", parent, True, None, None))

    dirs: list[Entry] = []
    files: list[Entry] = []
    with os.scandir(path) as it:
        for de in it:
            try:
                is_dir = de.is_dir()
                st = de.stat()
                size: int | None = None if is_dir else st.st_size
                mtime: float | None = st.st_mtime
            except OSError:  # битые симлинки и т.п.
                is_dir, size, mtime = de.is_dir(), None, None
            item = Entry(de.name, Path(de.path), is_dir, size, mtime)
            (dirs if is_dir else files).append(item)

    dirs.sort(key=lambda e: e.name.casefold())
    files.sort(key=lambda e: e.name.casefold())
    return entries + dirs + files


def display_path(path: Path) -> str:
    """Сокращаем домашний каталог до «~» — так панель читают лучше."""
    text = str(path)
    home = str(Path.home())
    if text == home:
        return "~"
    if text.startswith(home + os.sep):
        return "~" + text[len(home):]
    return text


def human_size(size: int | None) -> str:
    if size is None:
        return ""
    value = float(size)
    for unit in ("Б", "К", "М", "Г", "Т"):
        if value < 1024:
            return f"{value:.0f} {unit}" if unit == "Б" else f"{value:.1f} {unit}"
        value /= 1024
    return f"{value:.1f} П"


# ---------------------------------------------------------------------------
# Цветовая схема в духе классического Midnight Commander (NC-режим)
# ---------------------------------------------------------------------------

MC_BLUE = "#0000a8"    # фон экрана и панелей
MC_WHITE = "#ffffff"   # обычный текст, рамка активной панели
MC_GRAY = "#a8a8a8"    # неактивная рамка, строка-«курсор»
MC_YELLOW = "#ffff54"  # подписи функциональных клавиш в нижней строке

MC_THEME = Theme(
    name="mc",
    background=MC_BLUE,
    surface=MC_BLUE,
    panel=MC_BLUE,
    foreground=MC_WHITE,
    primary="#5555ff",   # каталоги и акценты — «яркий синий», как в MC
    secondary=MC_GRAY,
    accent=MC_GRAY,      # рамки диалогов — серые
    success=MC_WHITE,    # рамка активной панели
    warning=MC_YELLOW,
    error="#ff5555",
    dark=True,
    variables={
        # Выделенная строка: серый фон и чёрный текст, как курсор MC.
        "block-cursor-background": MC_GRAY,
        "block-cursor-foreground": "#000000",
        "block-cursor-text-style": "bold",
        # То же в неактивной панели — тусклее.
        "block-cursor-blurred-background": "#5f5f5f",
        "block-cursor-blurred-foreground": "#000000",
        "block-cursor-blurred-text-style": "none",
        "block-hover-background": "#ffffff 12%",
        # Выделение текста мышью.
        "screen-selection-background": MC_WHITE,
        "screen-selection-foreground": "#000000",
        # Нижняя строка «F1 … F10»: чёрная плашка, жёлтые клавиши.
        "footer-background": "#000000",
        "footer-foreground": MC_WHITE,
        "footer-item-background": "#000000",
        "footer-key-background": "#000000",
        "footer-key-foreground": MC_YELLOW,
        "footer-description-background": "#000000",
        "footer-description-foreground": MC_WHITE,
        # Полосы прокрутки — серые на синем.
        "scrollbar": MC_GRAY,
        "scrollbar-hover": MC_WHITE,
        "scrollbar-active": MC_WHITE,
        "scrollbar-background": MC_BLUE,
        "scrollbar-background-hover": MC_BLUE,
        "scrollbar-background-active": MC_BLUE,
    },
)


# ---------------------------------------------------------------------------
# Виджеты панелей
# ---------------------------------------------------------------------------

class FileItem(ListItem):
    """Одна строка файлового списка: Label + спрятанный в нём Entry."""

    def __init__(self, entry: Entry) -> None:
        self.entry = entry
        super().__init__(
            Label(entry.display),
            classes="dir" if entry.is_dir else "file",
        )


class FileList(ListView):
    """ListView, который хранит список Entry и переопределяет Enter.

    Унаследованные от ListView клавиши (стрелки, PageUp/Down) работают как
    обычно. Binding с тем же ключом в подклассе перекрывает родительский.
    """

    class Opened(Message):
        """Сообщение: по элементу нажали Enter. Всплывает до MCApp."""

        def __init__(self, list_view: FileList, entry: Entry) -> None:
            self.list_view = list_view
            self.entry = entry
            super().__init__()

    BINDINGS = [Binding("enter", "open", show=False)]

    def __init__(self, **kwargs) -> None:
        self.entries: list[Entry] = []
        super().__init__(**kwargs)

    @property
    def current_entry(self) -> Entry | None:
        index = self.index
        if index is None or not (0 <= index < len(self.entries)):
            return None
        return self.entries[index]

    def action_open(self) -> None:
        entry = self.current_entry
        if entry is not None:
            self.post_message(self.Opened(self, entry))

    def watch_index(self, old_index: int | None, new_index: int | None) -> None:
        # Сначала штатная подсветка выделения из ListView, затем статус-бар.
        parent_watch = getattr(super(), "watch_index", None)
        if parent_watch is not None:
            parent_watch(old_index, new_index)
        try:
            self.app.refresh_status()
        except Exception:
            pass

    def on_focus(self) -> None:
        self.app.set_active_by_list(self)


class FilePanel(Vertical):
    """Одна панель: рамка с путём + список файлов."""

    def __init__(self, path: Path, **kwargs) -> None:
        self.path = path
        self.list_view = FileList()
        super().__init__(**kwargs)

    def compose(self) -> ComposeResult:
        yield self.list_view

    async def on_mount(self) -> None:
        await self.reload()

    async def reload(self, select_name: str | None = None) -> None:
        """Перечитывает каталог и перестраивает список."""
        try:
            entries = scan_dir(self.path)
        except OSError as exc:  # каталог удалили или закрыли прямо во время работы
            self.app.notify(f"Не удалось читать {self.path}: {exc}", severity="error")
            self.path = Path.home()
            try:
                entries = scan_dir(self.path)
            except OSError:
                return

        lv = self.list_view
        lv.entries = entries
        await lv.clear()
        await lv.mount_all(FileItem(entry) for entry in entries)

        index = 0
        if select_name is not None:
            for i, entry in enumerate(entries):
                if entry.name == select_name:
                    index = i
                    break
        lv.index = index if entries else None

        self.border_title = display_path(self.path)
        self.border_subtitle = f"{max(len(entries) - 1, 0)} эл."
        self.app.refresh_status()

    async def change_dir(self, path: Path, select_name: str | None = None) -> bool:
        try:
            scan_dir(path)  # проверяем заранее, что каталог читается
        except OSError as exc:
            self.app.notify(f"Не удалось открыть {display_path(path)}: {exc}",
                            severity="error", title="Каталог")
            return False
        self.path = Path(path)
        await self.reload(select_name)
        return True


class StatusBar(Static):
    """Нижняя строка: что выбрано, размер, дата, сколько элементов."""

    def show(self, panel: FilePanel) -> None:
        entries = panel.list_view.entries
        count = max(len(entries) - 1, 0)
        entry = panel.list_view.current_entry
        if entry is None:
            self.update(f" {display_path(panel.path)}  ·  {count} эл. ")
            return
        kind = "каталог" if entry.is_dir else human_size(entry.size)
        mtime = (datetime.fromtimestamp(entry.mtime).strftime("%d.%m.%Y %H:%M")
                 if entry.mtime else "")
        parts = [entry.display, kind, mtime, f"{count} эл.", display_path(panel.path)]
        self.update("  ·  ".join(p for p in parts if p))


# ---------------------------------------------------------------------------
# Модальные экраны (диалоги)
# ---------------------------------------------------------------------------

class Prompt(ModalScreen[str | None]):
    """Однострочный ввод: путь назначения, имя каталога и т.п."""

    def __init__(self, title: str, initial: str = "") -> None:
        super().__init__()
        self.title_text = title
        self.initial = initial

    def compose(self) -> ComposeResult:
        with Container(id="dialog-box"):
            yield Static(self.title_text, id="dialog-title")
            yield Input(value=self.initial)
            yield Static("Enter — OK · Esc — отмена", classes="hint")

    def on_mount(self) -> None:
        self.query_one(Input).focus()

    def on_input_submitted(self, event: Input.Submitted) -> None:
        self.dismiss(event.value.strip() or None)

    def key_escape(self) -> None:
        self.dismiss(None)


class Confirm(ModalScreen[bool]):
    """Диалог «да / нет»."""

    BINDINGS = [
        Binding("y,enter", "yes", "Да"),
        Binding("n,escape", "no", "Нет"),
    ]

    def __init__(self, text: str) -> None:
        super().__init__()
        self.text = text

    def compose(self) -> ComposeResult:
        with Container(id="dialog-box"):
            yield Static(self.text, id="dialog-title")
            yield Static("Y / Enter — да · N / Esc — нет", classes="hint")

    def action_yes(self) -> None:
        self.dismiss(True)

    def action_no(self) -> None:
        self.dismiss(False)


class ViewScreen(ModalScreen[None]):
    """Быстрое чтение файла (F3): прокручиваемый текст, Esc — закрыть."""

    BINDINGS = [Binding("escape,enter", "dismiss", "Закрыть")]

    def __init__(self, path: str, text: str) -> None:
        super().__init__()
        self.file_path = path
        self.text = text

    def compose(self) -> ComposeResult:
        with Container(id="view-box"):
            yield Static(self.file_path, id="view-title")
            yield Static(self.text, id="view")


# ---------------------------------------------------------------------------
# Приложение
# ---------------------------------------------------------------------------

class MCApp(App):
    TITLE = " MC-TUI · учебный двухпанельный менеджер "

    CSS = """
    Header { background: #000000; color: $foreground; }

    #columns { width: 100%; height: 1fr; }

    FilePanel {
        width: 1fr;
        height: 100%;
        background: $background;
        color: $foreground;
        border: round $secondary;
        border-title-color: $foreground;
        border-title-style: bold;
    }
    FilePanel.active { border: round $success; }

    FileList { padding: 0 1; }

    /* Каталоги — «яркий синий» и жирный, файлы белые; строка-«курсор»
       перекрашивает текст в чёрный (block-cursor-foreground в теме). */
    FilePanel .dir Label { text-style: bold; color: $primary; }
    FilePanel ListItem.-highlight Label { color: #000000; }

    #status { height: 1; background: $panel; color: $foreground; }

    Prompt, Confirm { align: center middle; }
    #dialog-box {
        width: 78;
        height: auto;
        padding: 1 2;
        border: round $accent;
        background: $surface;
    }
    #dialog-box Input { border: tall $foreground; margin-top: 1; }
    .hint { text-style: italic dim; padding-top: 1; }

    ViewScreen { align: center middle; }
    #view-box {
        width: 92%;
        height: 92%;
        padding: 0 1;
        border: round $accent;
        background: $surface;
    }
    #view-title { text-style: bold; }
    #view { height: 1fr; overflow-y: auto; }
    """

    BINDINGS = [
        Binding("tab", "switch_panels", "Панели", priority=True),
        Binding("backspace", "go_up", "Вверх"),
        Binding("f3", "view", "Просмотр"),
        Binding("f5", "copy", "Копировать"),
        Binding("f6", "move", "Переместить"),
        Binding("f7", "mkdir", "Каталог"),
        Binding("f8", "delete", "Удалить"),
        Binding("f10", "quit", "Выход"),
    ]

    def __init__(self, left: Path, right: Path) -> None:
        super().__init__()
        self.register_theme(MC_THEME)
        self.theme = "mc"
        self._paths = [left, right]
        self._active_index = 0

    # --- композация и состояние панелей -----------------------------------

    def compose(self) -> ComposeResult:
        yield Header(show_clock=True)
        with Horizontal(id="columns"):
            yield FilePanel(self._paths[0], id="left")
            yield FilePanel(self._paths[1], id="right")
        yield StatusBar(id="status")
        yield Footer()

    async def on_mount(self) -> None:
        self._set_active(0)
        self.panels[0].list_view.focus()

    @property
    def panels(self) -> list[FilePanel]:
        return list(self.query(FilePanel))

    @property
    def active_panel(self) -> FilePanel:
        return self.panels[self._active_index]

    @property
    def other_panel(self) -> FilePanel:
        return self.panels[1 - self._active_index]

    def _set_active(self, index: int) -> None:
        self._active_index = index
        for i, panel in enumerate(self.panels):
            panel.set_class(i == index, "active")
        self.refresh_status()

    def set_active_by_list(self, list_view: FileList) -> None:
        """Его вызывает панель, получившая фокус мышью."""
        for i, panel in enumerate(self.panels):
            if panel.list_view is list_view:
                self._set_active(i)
                return

    def refresh_status(self) -> None:
        try:
            self.query_one(StatusBar).show(self.active_panel)
        except Exception:  # статус-бар ещё не появился на экран
            pass

    def action_switch_panels(self) -> None:
        index = 1 - self._active_index
        self._set_active(index)
        self.panels[index].list_view.focus()

    # --- навигация ----------------------------------------------------------

    async def on_file_list_opened(self, event: FileList.Opened) -> None:
        panel = next(p for p in self.panels if p.list_view is event.list_view)
        entry = event.entry
        if entry.is_dir:
            # При выходе «наверх» выделим ту папку, из которой вышли.
            select = panel.path.name if entry.name == ".." else None
            await panel.change_dir(entry.path, select_name=select)
        else:
            self.view_file(entry)

    async def action_go_up(self) -> None:
        panel = self.active_panel
        parent = panel.path.parent
        if parent != panel.path:
            await panel.change_dir(parent, select_name=panel.path.name)

    # --- операции ------------------------------------------------------------

    def view_file(self, entry: Entry) -> None:
        try:
            data = entry.path.read_bytes()
        except OSError as exc:
            self.notify(f"Не удалось прочитать: {exc}", severity="error", title="F3")
            return
        text = data[:MAX_VIEW_BYTES].decode("utf-8", errors="replace")
        if len(data) > MAX_VIEW_BYTES:
            text += f"\n… файл обрезан ({human_size(len(data))})"
        self.push_screen(ViewScreen(display_path(entry.path), text))

    def action_view(self) -> None:
        entry = self.active_panel.list_view.current_entry
        if entry is None:
            self.notify("Ничего не выбрано", severity="warning")
        elif not entry.is_dir:
            self.view_file(entry)

    async def _ask_dir(self, title: str) -> Path | None:
        """Спрашивает каталог назначения (по умолчанию — каталог другой панели)."""
        answer = await self.push_screen_wait(
            Prompt(title, initial=str(self.other_panel.path)))
        if not answer:
            return None
        target = Path(answer).expanduser()
        if not target.is_absolute():
            target = self.active_panel.path / target
        if not target.is_dir():
            self.notify(f"Каталога не существует: {target}", severity="error")
            return None
        return target

    # Действия с диалогами помечены @work: в Textual 8 диалог через
    # push_screen_wait можно ждать только внутри воркера. exclusive=True
    # не даст открыть два одинаковых диалога подряд.
    @work(exclusive=True)
    async def action_copy(self) -> None:
        entry = self.active_panel.list_view.current_entry
        if entry is None:
            self.notify("Ничего не выбрано", severity="warning")
            return
        dst_dir = await self._ask_dir(f"Скопировать «{entry.display}» в каталог:")
        if dst_dir is None:
            return
        dst = dst_dir / entry.name
        try:
            if entry.is_dir:
                shutil.copytree(entry.path, dst, dirs_exist_ok=True)
            else:
                if dst.exists():
                    if not await self._confirm(f"«{dst.name}» уже есть. Перезаписать?"):
                        return
                shutil.copy2(entry.path, dst)
        except (OSError, shutil.Error) as exc:
            self.notify(f"Не удалось скопировать: {exc}", severity="error", title="F5")
        else:
            self.notify(f"Скопировано в {display_path(dst_dir)}", title="F5")
            await self.other_panel.reload(select_name=entry.name)

    @work(exclusive=True)
    async def action_move(self) -> None:
        entry = self.active_panel.list_view.current_entry
        if entry is None:
            self.notify("Ничего не выбрано", severity="warning")
            return
        panel = self.active_panel
        answer = await self.push_screen_wait(Prompt(
            f"Переместить «{entry.display}» (каталог или новое имя):",
            initial=str(self.other_panel.path)))
        if not answer:
            return
        dst = Path(answer).expanduser()
        if not dst.is_absolute():
            dst = panel.path / dst
        try:
            if dst.is_dir():
                target = dst / entry.name
                if target.exists():
                    if not await self._confirm(f"«{target.name}» уже есть. Перезаписать?"):
                        return
                    shutil.rmtree(target) if target.is_dir() else target.unlink()
                shutil.move(str(entry.path), str(target))
            else:
                shutil.move(str(entry.path), str(dst))
        except (OSError, shutil.Error) as exc:
            self.notify(f"Не удалось переместить: {exc}", severity="error", title="F6")
        else:
            self.notify(f"Перемещено: {answer}", title="F6")
            await panel.reload()
            await self.other_panel.reload()

    @work(exclusive=True)
    async def action_mkdir(self) -> None:
        panel = self.active_panel
        name = await self.push_screen_wait(
            Prompt("Имя нового каталога:", initial="новая_папка"))
        if not name:
            return
        try:
            (panel.path / name).mkdir()
        except OSError as exc:
            self.notify(f"Не удалось создать: {exc}", severity="error", title="F7")
        else:
            self.notify(f"Создан каталог «{name}»", title="F7")
            await panel.reload(select_name=name)

    @work(exclusive=True)
    async def action_delete(self) -> None:
        panel = self.active_panel
        entry = panel.list_view.current_entry
        if entry is None:
            self.notify("Ничего не выбрано", severity="warning")
            return
        if not await self._confirm(
                f"Удалить «{entry.display}»? Каталоги удаляются рекурсивно."):
            return
        try:
            shutil.rmtree(entry.path) if entry.is_dir else entry.path.unlink()
        except OSError as exc:
            self.notify(f"Не удалось удалить: {exc}", severity="error", title="F8")
        else:
            self.notify(f"Удалено: {entry.display}", title="F8")
            await panel.reload()

    async def _confirm(self, text: str) -> bool:
        return await self.push_screen_wait(Confirm(text)) is True


def main() -> None:
    start = Path.cwd()
    args = [Path(a).expanduser() for a in sys.argv[1:3]]
    while len(args) < 2:
        args.append(start)
    MCApp(args[0], args[1]).run()


if __name__ == "__main__":
    main()
