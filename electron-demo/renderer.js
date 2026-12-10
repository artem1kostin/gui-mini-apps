// Процесс рендерера: логика интерфейса — обычный браузерный JavaScript.
// В отличие от WinForms здесь нет «долгоживущих» контролов: список —
// HTML-фрагмент, который перестраивается из данных при каждом изменении.

const input = document.getElementById('task-input');
const addButton = document.getElementById('add-button');
const list = document.getElementById('task-list');
const status = document.getElementById('status');

let tasks = []; // [{ title, done }, ...] — состояние приложения

// Единственный способ достучаться до файловой системы — «мост» из preload.js.
const loadTasks = () => window.tasksApi.load();
const saveTasks = () => window.tasksApi.save(tasks).catch(console.error);

function render() {
  list.replaceChildren(
    ...tasks.map((task, index) => {
      const li = document.createElement('li');
      if (task.done) li.classList.add('done');

      const checkbox = document.createElement('input');
      checkbox.type = 'checkbox';
      checkbox.checked = task.done;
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
      remove.addEventListener('click', () => {
        tasks.splice(index, 1);
        render();
        saveTasks();
      });

      li.append(checkbox, title, remove);
      return li;
    })
  );

  const done = tasks.filter((task) => task.done).length;
  status.textContent = `Всего задач: ${tasks.length}    Выполнено: ${done}`;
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

// Начальная загрузка: читаем список в главном процессе и рисуем его.
loadTasks().then((saved) => {
  tasks = Array.isArray(saved) ? saved : [];
  render();
});
