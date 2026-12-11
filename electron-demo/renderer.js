// Процесс рендерера: логика интерфейса — обычный браузерный JavaScript.
// В отличие от WinForms здесь нет «долгоживущих» контролов: список —
// HTML-фрагмент, который перестраивается из данных при каждом изменении.

const input = document.getElementById('task-input');
const addButton = document.getElementById('add-button');
const searchInput = document.getElementById('search-input');
const filterButtons = [...document.querySelectorAll('[data-filter]')];
const themeToggle = document.getElementById('theme-toggle');
const clearCompleted = document.getElementById('clear-completed');
const list = document.getElementById('task-list');
const emptyState = document.getElementById('empty-state');
const status = document.getElementById('status');

const THEME_KEY = 'electron-demo-theme';
let tasks = []; // [{ title, done }, ...] — состояние приложения
let currentFilter = 'all';
let searchQuery = '';

// Единственный способ достучаться до файловой системы — «мост» из preload.js.
const loadTasks = () => window.tasksApi.load();
const saveTasks = () => window.tasksApi.save(tasks).catch(console.error);

function getVisibleTasks() {
  const query = searchQuery.trim().toLocaleLowerCase();

  // Сохраняем исходный индекс: после фильтрации он нужен для изменения и
  // удаления именно той задачи, на которую нажал пользователь.
  return tasks
    .map((task, index) => ({ task, index }))
    .filter(({ task }) => {
      const matchesFilter = currentFilter === 'all'
        || (currentFilter === 'active' && !task.done)
        || (currentFilter === 'done' && task.done);
      const matchesSearch = !query
        || task.title.toLocaleLowerCase().includes(query);
      return matchesFilter && matchesSearch;
    });
}

function render() {
  const visibleTasks = getVisibleTasks();
  list.replaceChildren(
    ...visibleTasks.map(({ task, index }) => {
      const li = document.createElement('li');
      if (task.done) li.classList.add('done');

      const checkbox = document.createElement('input');
      checkbox.type = 'checkbox';
      checkbox.checked = task.done;
      checkbox.setAttribute('aria-label', `Отметить «${task.title}»`);
      checkbox.addEventListener('change', () => {
        task.done = checkbox.checked;
        render();
        saveTasks();
      });

      const title = document.createElement('span');
      title.className = 'title';
      title.textContent = task.title;

      const remove = document.createElement('button');
      remove.type = 'button';
      remove.textContent = 'Удалить';
      remove.setAttribute('aria-label', `Удалить задачу «${task.title}»`);
      remove.addEventListener('click', () => {
        tasks.splice(index, 1);
        render();
        saveTasks();
      });

      li.append(checkbox, title, remove);
      return li;
    })
  );

  emptyState.hidden = visibleTasks.length > 0;
  if (tasks.length === 0) {
    emptyState.textContent = 'Список задач пуст. Добавьте первую задачу выше.';
  } else {
    emptyState.textContent = 'По выбранному фильтру задачи не найдены.';
  }

  const done = tasks.filter((task) => task.done).length;
  status.textContent = `Всего: ${tasks.length} · Выполнено: ${done} · Показано: ${visibleTasks.length}`;
  clearCompleted.disabled = done === 0;
  filterButtons.forEach((button) => {
    button.setAttribute('aria-pressed', String(button.dataset.filter === currentFilter));
  });
}

function applyTheme(theme, persist = true) {
  const isDark = theme === 'dark';
  document.documentElement.dataset.theme = isDark ? 'dark' : 'light';
  themeToggle.textContent = isDark ? 'Светлая тема' : 'Тёмная тема';
  themeToggle.setAttribute('aria-pressed', String(isDark));

  if (persist) {
    try {
      localStorage.setItem(THEME_KEY, isDark ? 'dark' : 'light');
    } catch (error) {
      console.warn('Не удалось сохранить тему:', error);
    }
  }
}

function restoreTheme() {
  let savedTheme = null;
  try {
    savedTheme = localStorage.getItem(THEME_KEY);
  } catch (error) {
    console.warn('Не удалось прочитать тему:', error);
  }

  if (savedTheme === 'dark' || savedTheme === 'light') {
    applyTheme(savedTheme, false);
    return;
  }

  const prefersDark = window.matchMedia
    && window.matchMedia('(prefers-color-scheme: dark)').matches;
  applyTheme(prefersDark ? 'dark' : 'light', false);
}

function normalizeTasks(saved) {
  // Старый формат [{ title, done }] остаётся совместимым с новой версией.
  if (!Array.isArray(saved)) return [];
  return saved
    .filter((task) => task && typeof task.title === 'string')
    .map((task) => ({ title: task.title, done: Boolean(task.done) }));
}

function addTask() {
  const title = input.value.trim();
  if (!title) return;

  tasks.push({ title, done: false });
  input.value = '';
  input.focus();
  render();
  saveTasks();
}

addButton.addEventListener('click', addTask);
input.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') addTask();
});

searchInput.addEventListener('input', () => {
  searchQuery = searchInput.value;
  render();
});

filterButtons.forEach((button) => {
  button.addEventListener('click', () => {
    currentFilter = button.dataset.filter;
    render();
  });
});

themeToggle.addEventListener('click', () => {
  const nextTheme = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
  applyTheme(nextTheme);
});

clearCompleted.addEventListener('click', () => {
  tasks = tasks.filter((task) => !task.done);
  render();
  saveTasks();
});

restoreTheme();
render();

// Начальная загрузка: читаем список в главном процессе и рисуем его.
loadTasks()
  .then((saved) => {
    tasks = normalizeTasks(saved);
    render();
  })
  .catch((error) => {
    console.error('Не удалось загрузить задачи:', error);
    render();
  });
