# Win32 API — нативное окно на C

Небольшое учебное Windows-приложение на C без GUI-фреймворков. Оно создаёт главное окно, рисует прямоугольник и текст средствами GDI, а также содержит меню и модальный диалог About.

## Что демонстрируется

- Регистрация класса окна и создание окна через Win32 API.
- Цикл сообщений и оконная процедура (`WndProc`), обработка `WM_COMMAND`, `WM_PAINT` и `WM_DESTROY`.
- Ресурсы Windows: меню, акселераторы и диалог в `app.rc`.
- Рисование через GDI и корректное освобождение созданных объектов GDI.

## Сборка

Требуются Windows и инструменты C/C++ из Visual Studio (включая `cl.exe` и `rc.exe`). Выполняйте команды в **Developer Command Prompt for Visual Studio** из каталога проекта:

```bat
rc app.rc
cl /W4 main.c app.res user32.lib gdi32.lib /link /SUBSYSTEM:WINDOWS /OUT:win32demo.exe
```

Запустите собранное приложение:

```bat
win32demo.exe
```
